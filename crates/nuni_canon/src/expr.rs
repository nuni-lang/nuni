//! Expressions and patterns.
//!
//! - Every pattern group (a definition's or lambda's parameters, a `case` branch, the names a
//!   `let` binds) binds each name once and shadows no local or top-level name in scope
//!   (`Pattern.verify`, `Env.addLocals`); imported names may be shadowed.
//! - Constructor patterns take exactly their constructor's arguments; a record alias's
//!   constructor is not a pattern.
//! - Operator chains are grouped by precedence, then associativity: two operators of equal
//!   precedence group only if both are left- or both right-associative (`runBinopStepper`).
//! - A `let` may be recursive only through functions: a cycle among its bindings (counting
//!   every use, also under lambdas) that includes a value or a destructuring is an error
//!   (`detectCycles`).
//! - An annotation has at least as many arrows as its definition has parameters, after
//!   aliases are expanded (`gatherTypedArgs`).

use nuni_base::hash::FxHashSet as HashSet;
use nuni_base::{ByteRange, Idx, Symbol, codes, graph};
use nuni_ir::{
    AnnId, AnnKind, Assoc, DefIndex, ExprId, ExprKind, GlobalRef, ItemKind, ItemRef, LetDef, Literal,
    LocalId, PatId, PatKind, PatLit, Range, TypeView,
};
use nuni_syntax::ast::{self, Expr, Pattern};
use nuni_syntax::{NodeId, TokenKind};

use super::Lower;
use super::messages::{self, Subject};

/// One `let` being canonicalized: per binding, the bindings its body uses.
pub(super) struct LetFrame {
    deps: Vec<Vec<u32>>,
    /// The binding whose body is being canonicalized.
    current: Option<u32>,
}

/// A name a pattern binds.
type Bind = (Symbol, ByteRange, LocalId);

/// What one `let` binding binds: a definition its name (when it has one), a destructuring
/// its pattern's names.
#[derive(Clone, Copy)]
enum Binding<'t> {
    Def(ast::ValueDecl<'t>, Option<LocalId>),
    Destructure(Option<ast::LetDestructure<'t>>, PatId),
}

/// An operator in a chain.
#[derive(Clone, Copy)]
pub(super) struct Op {
    func: GlobalRef,
    assoc: Assoc,
    prec: u8,
    at: ByteRange,
}

impl Lower<'_> {
    pub(super) fn push_expr(&mut self, kind: ExprKind, at: ByteRange) -> ExprId {
        self.hir.expr_span.push(at);
        self.hir.exprs.push(kind)
    }

    pub(super) fn error_expr(&mut self, at: ByteRange) -> ExprId {
        self.push_expr(ExprKind::Error, at)
    }

    fn push_pat(&mut self, kind: PatKind, at: ByteRange) -> PatId {
        self.hir.pat_span.push(at);
        self.hir.pats.push(kind)
    }

    /// Leaves every scope entered since `mark`.
    pub(super) fn exit_scope(&mut self, mark: usize) {
        for name in self.scope.drain(mark..) {
            if let Some(b) = self.in_scope.get_mut(&name) {
                b.pop();
            }
        }
    }

    /// Checks one group of bound names (distinct, shadowing nothing in scope) and brings
    /// them into scope.
    fn enter(&mut self, binds: &[Bind]) {
        // Groups are small: a linear scan for repeats unless one is large.
        let mut seen: HashSet<Symbol> = HashSet::default();
        let large = binds.len() > 16;
        for (i, &(name, at, _)) in binds.iter().enumerate() {
            let repeated =
                if large { !seen.insert(name) } else { binds[..i].iter().any(|b| b.0 == name) };
            if repeated {
                let msg = messages::bound_twice(self.text(name));
                self.names(codes::DUPLICATE_PARAMETER, at, msg);
            } else if self.in_scope.get(&name).is_some_and(|b| !b.is_empty())
                || self.top.contains_key(&name)
            {
                let msg = messages::shadowing(self.text(name));
                self.names(codes::SHADOWING, at, msg);
            }
        }
        for &(name, _, local) in binds {
            self.scope.push(name);
            self.in_scope.entry(name).or_default().push(local);
        }
    }

    // ---- patterns ----

    fn bind(&mut self, tok: u32, binds: &mut Vec<Bind>) -> Option<LocalId> {
        let (_, name) = self.sym_of(tok)?;
        let at = self.token_bytes(tok);
        let local = self.hir.locals.push((name, at));
        binds.push((name, at, local));
        Some(local)
    }

    /// A pattern; the names it binds are added to `binds` (`Pattern.canonicalize`).
    fn pattern(&mut self, id: NodeId, binds: &mut Vec<Bind>) -> PatId {
        let t = self.c.tree;
        let at = t.extent(id);
        let k = match Pattern::of(t, id) {
            Pattern::Var(v) => match v.name().and_then(|tok| self.bind(tok, binds)) {
                Some(l) => PatKind::Var(l),
                None => PatKind::Error,
            },
            Pattern::Anything(_) => PatKind::Anything,
            Pattern::Unit(_) => PatKind::Unit,
            Pattern::Literal(l) => match l.literal() {
                Some(k) => self.pattern_literal(k).map_or(PatKind::Error, PatKind::Literal),
                None => PatKind::Error,
            },
            Pattern::Paren(p) => match p.inner() {
                Some(inner) => return self.pattern(inner, binds),
                None => PatKind::Error,
            },
            Pattern::Tuple(p) => {
                let parts = self.lowered(|v| p.parts_into(v), |s, c| s.pattern(c, binds));
                if parts.len() > 3 {
                    self.names(codes::TUPLE_TOO_LARGE, at, messages::TUPLE_TOO_LARGE);
                    PatKind::Error
                } else {
                    PatKind::Tuple(self.hir.push_extra(parts.into_iter().map(|p| p.0)))
                }
            }
            Pattern::List(p) => {
                let parts = self.lowered(|v| p.items_into(v), |s, c| s.pattern(c, binds));
                PatKind::List(self.hir.push_extra(parts.into_iter().map(|p| p.0)))
            }
            Pattern::Cons(p) => {
                // `a :: b :: c` is `a :: (b :: c)`.
                let mut parts = self.lowered(|v| p.parts_into(v), |s, c| s.pattern(c, binds));
                let Some(mut rest) = parts.pop() else { return self.push_pat(PatKind::Error, at) };
                while let Some(head) = parts.pop() {
                    let span = self.hir.pat_span[head].to(at);
                    rest = self.push_pat(PatKind::Cons(head, rest), span);
                }
                return rest;
            }
            Pattern::As(p) => {
                let inner = match p.inner() {
                    Some(c) => self.pattern(c, binds),
                    None => self.push_pat(PatKind::Error, at),
                };
                match p.name().and_then(|k| self.bind(k, binds)) {
                    Some(l) => PatKind::Alias(inner, l),
                    None => PatKind::Error,
                }
            }
            Pattern::Record(p) => {
                let mut toks = Vec::new();
                p.fields_into(&mut toks);
                let locals: Vec<u32> =
                    toks.into_iter().filter_map(|k| self.bind(k, binds)).map(|l| l.0).collect();
                PatKind::Record(self.hir.push_extra(locals))
            }
            Pattern::Ctor(c) => return self.ctor_pattern(c, at, binds),
            Pattern::Hole(_) => PatKind::Error,
        };
        self.push_pat(k, at)
    }

    /// A literal pattern's value; a `Char` or `String` enters the module's literal pool on
    /// its first occurrence. A float is no pattern (a Syntax error).
    fn pattern_literal(&mut self, tok: u32) -> Option<PatLit> {
        let kind = self.c.tree.token_kind(tok);
        let token = &self.c.source[self.token_bytes(tok).as_usize()];
        let is_char = match kind {
            TokenKind::Int => return Some(PatLit::Int(super::literal::int_value(token))),
            TokenKind::Char => true,
            TokenKind::String | TokenKind::MultiString => false,
            _ => return None,
        };
        let mut text = Vec::with_capacity(token.len());
        super::literal::text(token, kind, &mut text);
        let pool = &mut self.hir.pat_texts;
        let id = *self
            .literal_ids
            .entry((is_char, text))
            .or_insert_with_key(|(_, text)| pool.push(text));
        Some(if is_char { PatLit::Char(id) } else { PatLit::Str(id) })
    }

    /// An expression literal, its value entering the module's expression-literal pool: an `Int`'s value,
    /// a `Float` as written, the bytes of a `String` or `Char`.
    fn expr_literal(&mut self, tok: u32) -> Literal {
        let kind = self.c.tree.token_kind(tok);
        let token = &self.c.source[self.token_bytes(tok).as_usize()];
        let hir = &mut self.hir;
        let is_char = match kind {
            TokenKind::Int => {
                return Literal::Int(hir.lit_ints.push(super::literal::int_value(token)));
            }
            TokenKind::Float => return Literal::Float(hir.lit_texts.push(token)),
            TokenKind::Char => true,
            TokenKind::String | TokenKind::MultiString => false,
            _ => return Literal::Unit,
        };
        let id = hir.lit_texts.push_with(|bytes| super::literal::text(token, kind, bytes));
        if is_char { Literal::Char(id) } else { Literal::String(id) }
    }

    /// `Ctor p…` (`canonicalizeCtor`): arity, and no record-alias constructor.
    fn ctor_pattern(&mut self, c: ast::PCtor, at: ByteRange, binds: &mut Vec<Bind>) -> PatId {
        let args = self.lowered(|v| c.args_into(v), |s, c| s.pattern(c, binds));
        let Some(tok) = c.name() else { return self.push_pat(PatKind::Error, at) };
        let Some((qual, name)) = self.sym_of(tok) else { return self.push_pat(PatKind::Error, at) };
        let name_at = self.token_bytes(tok);
        let Some(g) = self.find_ctor(qual, name, name_at) else {
            return self.push_pat(PatKind::Error, at);
        };
        if g.item.kind() == ItemKind::Alias {
            let msg = messages::pattern_record_ctor(self.text(name));
            self.names(codes::PATTERN_RECORD_CTOR, at, msg);
            return self.push_pat(PatKind::Error, at);
        }
        let arity = self.ctor_arity(g);
        if arity != args.len() {
            let msg = messages::pattern_arity(self.text(name), arity, args.len());
            self.names(codes::PATTERN_ARITY, at, msg);
            return self.push_pat(PatKind::Error, at);
        }
        let head = self.hir.heads.len() as u32;
        self.hir.heads.push(g);
        let args = self.hir.push_extra(args.into_iter().map(|p| p.0));
        self.push_pat(PatKind::Ctor { head, args }, at)
    }

    /// A constructor by name (`Env.findCtor`, `findCtorQual`).
    pub(super) fn find_ctor(
        &mut self,
        qual: Option<Symbol>,
        name: Symbol,
        at: ByteRange,
    ) -> Option<GlobalRef> {
        self.find_named(
            |l| &l.top_ctors,
            super::env::Ns::Ctors,
            Subject::Constructor,
            qual,
            name,
            at,
        )
    }

    fn ctor_arity(&self, g: GlobalRef) -> usize {
        let k = g.item.index() as usize;
        if g.module == self.c.module {
            self.own_ctor_arity.get(k).copied().unwrap_or(0) as usize
        } else {
            self.foreign.interfaces[&g.module].ctors[k].args.len()
        }
    }

    // ---- functions ----

    /// Lowers the parameters and body of a definition or a lambda (`id`'s pattern children,
    /// then its one other child). A lambda's body is `delayed`: references in it do not count
    /// as direct uses for the cycle check.
    pub(super) fn function(&mut self, id: NodeId, delayed: bool) -> (Range<PatId>, ExprId) {
        let t = self.c.tree;
        let mut pats = self.take();
        let body_node = if let Some(d) = ast::ValueDecl::cast(t, id) {
            d.params_into(&mut pats);
            d.body()
        } else if let Some(l) = ast::ELambda::cast(t, id) {
            l.params_into(&mut pats);
            l.body()
        } else {
            None
        };
        let mark = self.scope.len();
        let mut binds = Vec::new();
        let params: Vec<PatId> = pats.iter().map(|&p| self.pattern(p, &mut binds)).collect();
        self.enter(&binds);
        self.give(pats);
        self.lambda_depth += u32::from(delayed);
        let body = match body_node {
            Some(b) => self.expr(b),
            None => {
                let at = self.c.tree.extent(id);
                self.error_expr(at)
            }
        };
        self.lambda_depth -= u32::from(delayed);
        self.exit_scope(mark);
        (self.hir.push_extra(params.into_iter().map(|p| p.0)), body)
    }

    /// Whether an annotation has fewer arrows than `params`, after expanding aliases
    /// (`gatherTypedArgs`, `AnnotationTooShort`); `None` when its type is cut at the depth.
    pub(super) fn annotation_too_short(&self, ann: AnnId, params: usize) -> Option<bool> {
        if params == 0 {
            return Some(false);
        }
        // Enough arrows written: no alias needs expanding (the common case, without a table).
        let mut arrows = 0;
        let mut a = ann;
        while let AnnKind::Arrow(_, r) = self.hir.anns[a] {
            arrows += 1;
            a = r;
        }
        if arrows >= params {
            return Some(false);
        }
        let mut b = self.builder();
        let mut ty = b.ann(ann);
        if b.cut().is_some() {
            return None;
        }
        for _ in 0..params {
            let d = b.table().unalias(ty);
            match b.table().view(d) {
                TypeView::Fn(_, r) => ty = r,
                TypeView::Error => return Some(false),
                _ => return Some(true),
            }
        }
        Some(false)
    }

    /// Checks a definition's annotation against its parameters.
    pub(super) fn check_annotation(
        &mut self,
        ann: Option<AnnId>,
        params: usize,
        name: Symbol,
        at: ByteRange,
    ) {
        let Some(a) = ann else { return };
        match self.annotation_too_short(a, params) {
            Some(true) => {
                let msg = messages::annotation_too_short(self.text(name));
                self.names(codes::ANNOTATION_TOO_SHORT, at, msg);
            }
            Some(false) => {}
            None => self.depth_limit(a),
        }
    }

    // ---- expressions ----

    /// A variable or constructor reference (`findVar`, `findVarQual`, `findCtor`).
    fn var(&mut self, tok: u32, at: ByteRange) -> ExprId {
        let kind = self.c.tree.token_kind(tok);
        let Some((qual, name)) = self.sym_of(tok) else { return self.error_expr(at) };
        let upper = matches!(kind, TokenKind::UpperName | TokenKind::QualUpper);
        if upper {
            return match self.find_ctor(qual, name, at) {
                Some(g) => self.push_expr(ExprKind::Global(g), at),
                None => self.error_expr(at),
            };
        }
        if qual.is_none() {
            if let Some(&local) = self.in_scope.get(&name).and_then(|b| b.last()) {
                if let Some(&(f, n)) = self.let_node_of.get(&local)
                    && let Some(c) = self.let_frames[f as usize].current
                {
                    self.let_frames[f as usize].deps[c as usize].push(n);
                }
                return self.push_expr(ExprKind::Local(local), at);
            }
            if let Some(&item) = self.top.get(&name) {
                if item.kind() == ItemKind::Method && self.poisoned.contains(&item) {
                    return self.error_expr(at);
                }
                let r = self.own_value(item);
                return self.push_expr(ExprKind::Global(r), at);
            }
        }
        if let Some(q) = qual {
            let l = self.foreign.qualified(super::env::Ns::Values, q, name);
            if matches!(l, super::env::Lookup::Missing)
                && self.c.kernel
                && self.text(q).starts_with("Nuni.Kernel.")
            {
                return self.push_expr(ExprKind::Kernel(q, name), at);
            }
            return match self.report_lookup(Subject::Variable, qual, name, at, l) {
                Some(g) => self.push_expr(ExprKind::Global(g), at),
                None => self.error_expr(at),
            };
        }
        let l = self.foreign.exposed(super::env::Ns::Values, name);
        match self.report_lookup(Subject::Variable, None, name, at, l) {
            Some(g) => self.push_expr(ExprKind::Global(g), at),
            None => self.error_expr(at),
        }
    }

    /// Node `id` lowered, or an `Error` at `at` where it is absent.
    fn expr_or_error(&mut self, id: Option<NodeId>, at: ByteRange) -> ExprId {
        match id {
            Some(e) => self.expr(e),
            None => self.error_expr(at),
        }
    }

    pub(super) fn expr(&mut self, id: NodeId) -> ExprId {
        let t = self.c.tree;
        let at = t.extent(id);
        match Expr::of(t, id) {
            Expr::Literal(l) => {
                let lit = l.literal().map_or(Literal::Unit, |tok| self.expr_literal(tok));
                self.push_expr(ExprKind::Literal(lit), at)
            }
            Expr::Var(v) => match v.name() {
                Some(tok) => self.var(tok, at),
                None => self.error_expr(at),
            },
            Expr::Lambda(_) => {
                let (params, body) = self.function(id, true);
                self.push_expr(ExprKind::Lambda { params, body }, at)
            }
            Expr::Call(c) => {
                let parts = self.lowered(|v| c.parts_into(v), Self::expr);
                let Some((&func, args)) = parts.split_first() else { return self.error_expr(at) };
                let args = self.hir.push_extra(args.iter().map(|a| a.0));
                self.push_expr(ExprKind::Call { func, args }, at)
            }
            Expr::Paren(p) => self.expr_or_error(p.inner(), at),
            Expr::Unit(_) => self.push_expr(ExprKind::Literal(Literal::Unit), at),
            Expr::Hole(_) => self.error_expr(at),
            Expr::Negate(n) => match n.inner() {
                Some(e) => {
                    let e = self.expr(e);
                    // The smallest `Int` is one number, not another's negation: that would be too large.
                    let digits = &self.c.source[self.hir.expr_span[e].as_usize()];
                    if matches!(self.hir.exprs[e], ExprKind::Literal(Literal::Int(_)))
                        && digits == b"9223372036854775808"
                    {
                        self.hir.expr_span[e] = at;
                        return e;
                    }
                    self.push_expr(ExprKind::Negate(e), at)
                }
                None => self.error_expr(at),
            },
            Expr::List(l) => {
                let items = self.lowered(|v| l.items_into(v), Self::expr);
                let r = self.hir.push_extra(items.into_iter().map(|e| e.0));
                self.push_expr(ExprKind::List(r), at)
            }
            Expr::Tuple(p) => {
                let parts = self.lowered(|v| p.parts_into(v), Self::expr);
                let n = parts.len();
                let r = self.hir.push_extra(parts.into_iter().map(|e| e.0));
                if n > 3 {
                    self.names(codes::TUPLE_TOO_LARGE, at, messages::TUPLE_TOO_LARGE);
                    return self.error_expr(at);
                }
                self.push_expr(ExprKind::Tuple(r), at)
            }
            Expr::Record(r) => {
                let fields = self.fields(|v| r.fields_into(v));
                self.push_expr(ExprKind::Record(fields), at)
            }
            Expr::RecordUpdate(u) => {
                let record = match u.record() {
                    Some(k) => {
                        let a = self.token_bytes(k);
                        self.var(k, a)
                    }
                    None => self.error_expr(at),
                };
                let fields = self.fields(|v| u.fields_into(v));
                self.push_expr(ExprKind::Update { record, fields }, at)
            }
            Expr::Access(a) => {
                let record = self.expr_or_error(a.record(), at);
                match a.field().and_then(|k| self.sym_of(k)) {
                    Some((_, field)) => self.push_expr(ExprKind::Access { record, field }, at),
                    None => self.error_expr(at),
                }
            }
            Expr::Accessor(a) => match a.field().and_then(|k| self.sym_of(k)) {
                Some((_, field)) => self.push_expr(ExprKind::Accessor(field), at),
                None => self.error_expr(at),
            },
            Expr::If(i) => self.if_expr(i, at),
            Expr::Case(c) => self.case(c, at),
            Expr::Let(l) => self.let_expr(l, at),
            Expr::Do(d) => self.do_block(d, at),
            Expr::BinOps(b) => self.binops(b, at),
            Expr::OperatorRef(r) => {
                let symbol = self.op_symbol(|v| r.ops_into(v));
                match self.operator(symbol, at) {
                    Some(op) => self.push_expr(ExprKind::Global(op.func), at),
                    None => self.error_expr(at),
                }
            }
        }
    }

    /// `if c then a else …`: (condition, branch) pairs and a final `else`, lowered in source
    /// order. Recovery can leave an `if` short (a syntax error already rejects the module).
    fn if_expr(&mut self, i: ast::EIf, at: ByteRange) -> ExprId {
        // Condition, branch, …, `else` branch: canon lowers only clean items' bodies, whose
        // `if` holds exactly these.
        let mut parts = self.take();
        i.parts_into(&mut parts);
        let mut pairs: Vec<u32> = Vec::with_capacity(parts.len());
        for &p in &parts {
            let e = self.expr(p);
            pairs.push(e.0);
        }
        let whole = parts.len() % 2 == 1;
        self.give(parts);
        match pairs.pop() {
            Some(otherwise) if whole => {
                let branches = self.hir.push_extra(pairs);
                self.push_expr(ExprKind::If { branches, otherwise: ExprId(otherwise) }, at)
            }
            _ => self.error_expr(at),
        }
    }

    /// `f = e, …` of a record or an update (the `EField`s `fill` lists), `f` alone being `f = f`: each field once
    /// (`Dups.checkFields`).
    fn fields(&mut self, fill: impl FnOnce(&mut Vec<NodeId>)) -> Range<(Symbol, ExprId)> {
        let t = self.c.tree;
        let mut nodes = self.take();
        fill(&mut nodes);
        let mut seen: HashSet<Symbol> = HashSet::default();
        let mut pairs = Vec::new();
        for f in nodes.iter().filter_map(|&f| ast::EField::cast(t, f)) {
            let Some(k) = f.name() else { continue };
            let Some((_, name)) = self.sym_of(k) else { continue };
            let value = match f.value() {
                Some(value) => self.expr(value),
                None => self.var(k, self.token_bytes(k)),
            };
            if !seen.insert(name) {
                let msg = messages::duplicate_field(self.text(name));
                self.names(codes::DUPLICATE_FIELD, self.token_bytes(k), msg);
                continue;
            }
            pairs.push(name.as_u32());
            pairs.push(value.0);
        }
        self.give(nodes);
        self.hir.push_extra(pairs)
    }

    fn case(&mut self, c: ast::ECase, at: ByteRange) -> ExprId {
        let t = self.c.tree;
        let scrutinee = self.expr_or_error(c.scrutinee(), at);
        let mut branches = self.take();
        c.branches_into(&mut branches);
        let mut pairs = Vec::new();
        for b in branches.iter().filter_map(|&b| ast::CaseBranch::cast(t, b)) {
            let mark = self.scope.len();
            let mut binds = Vec::new();
            let pat = match b.pattern() {
                Some(p) => self.pattern(p, &mut binds),
                None => self.push_pat(PatKind::Error, at),
            };
            self.enter(&binds);
            let body = self.expr_or_error(b.body(), at);
            self.exit_scope(mark);
            pairs.push(pat.0);
            pairs.push(body.0);
        }
        self.give(branches);
        let branches = self.hir.push_extra(pairs);
        self.push_expr(ExprKind::Case { scrutinee, branches }, at)
    }

    /// `let … in body` (`canonicalizeLet`).
    fn let_expr(&mut self, l: ast::LetExpr, at: ByteRange) -> ExprId {
        let mut decls = Vec::new();
        l.defs_into(&mut decls);
        let mark = self.scope.len();
        let defs = self.let_defs(&decls, at);
        let body = self.expr_or_error(l.body(), at);
        self.exit_scope(mark);
        self.push_expr(ExprKind::Let { defs, body }, at)
    }

    /// A `do` block (`docs/spec/05-names.md`, *names.do*): `p <- e` and the lines after it are
    /// `andThen (\p -> lines) e`, with `Basics`' method whatever is in scope; a line that is a
    /// step alone binds `()`; `let` definitions are those of a `let` around the lines after them.
    /// The lines are walked down, each in the scope of those before it, then the calls built up
    /// from the last. They are noted in [`Hir::do_lines`](nuni_ir::Hir::do_lines).
    fn do_block(&mut self, d: ast::EDo, at: ByteRange) -> ExprId {
        /// What a line puts around those after it, and where the line starts.
        enum Around {
            Step { step: ExprId, params: Range<PatId> },
            Let(Range<nuni_ir::LetDefId>),
        }
        let t = self.c.tree;
        let mut lines = self.take();
        d.lines_into(&mut lines);
        let last = lines.pop();
        let mark = self.scope.len();
        let mut around: Vec<(Around, u32)> = Vec::with_capacity(lines.len());
        let mut delayed = 0;
        for &line in &lines {
            let line_at = t.extent(line);
            if let Some(l) = ast::DoLet::cast(t, line) {
                let mut decls = Vec::new();
                l.defs_into(&mut decls);
                let defs = self.let_defs(&decls, line_at);
                around.push((Around::Let(defs), line_at.start));
                continue;
            }
            let bind = ast::DoBind::cast(t, line);
            let step = match bind {
                Some(b) => self.expr_or_error(b.step(), line_at),
                None => self.expr(line),
            };
            let mut binds = Vec::new();
            let pat = match bind.map(|b| b.pattern()) {
                Some(Some(p)) => self.pattern(p, &mut binds),
                Some(None) => self.push_pat(PatKind::Error, line_at),
                None => self.push_pat(PatKind::Unit, line_at),
            };
            self.enter(&binds);
            // What follows is in a function: its references are no direct uses.
            self.lambda_depth += 1;
            delayed += 1;
            let params = self.hir.push_extra([pat.0]);
            around.push((Around::Step { step, params }, line_at.start));
        }
        self.give(lines);
        let mut body = self.expr_or_error(last, at);
        self.lambda_depth -= delayed;
        self.exit_scope(mark);

        let word = ByteRange { start: at.start, end: at.start + 2 };
        while let Some((line, start)) = around.pop() {
            let first = around.is_empty();
            let rest = if first { at } else { ByteRange { start, end: at.end } };
            body = match line {
                Around::Let(defs) => self.push_expr(ExprKind::Let { defs, body }, rest),
                Around::Step { step, params } => {
                    let func = match self.and_then() {
                        Some(g) => self.push_expr(ExprKind::Global(g), word),
                        None => {
                            self.names(codes::UNKNOWN_OPERATOR, word, messages::DO_WITHOUT_BASICS);
                            return self.error_expr(at);
                        }
                    };
                    let next = self.push_expr(ExprKind::Lambda { params, body }, rest);
                    let args = self.hir.push_extra([next.0, step.0]);
                    self.push_expr(ExprKind::Call { func, args }, rest)
                }
            };
            self.hir.do_lines.push((body, first));
        }
        body
    }

    /// `Basics`' method `andThen`, which `do` means.
    fn and_then(&mut self) -> Option<GlobalRef> {
        let (&module, basics) = self
            .foreign
            .interfaces
            .iter()
            .find(|(_, i)| i.canonical.is_core(Symbol::BASICS))?;
        let k = basics.methods.iter().position(|m| m.name == Symbol::AND_THEN)?;
        Some(GlobalRef { module, item: ItemRef::new(ItemKind::Method, k as u32) })
    }

    /// The definitions of a `let`, in dependency order; what they bind is left in scope.
    fn let_defs(&mut self, decls: &[NodeId], at: ByteRange) -> Range<nuni_ir::LetDefId> {
        let t = self.c.tree;
        let frame = self.let_frames.len() as u32;
        self.let_frames.push(LetFrame { deps: vec![Vec::new(); decls.len()], current: None });

        // The bindings: every definition's name and every destructuring's names, checked
        // together, in scope for every body.
        let mut binds = Vec::new();
        let mut nodes: Vec<(NodeId, Binding)> = Vec::new();
        let mut owned: Vec<LocalId> = Vec::new();
        for (n, &d) in decls.iter().enumerate() {
            let before = binds.len();
            let binding = match ast::ValueDecl::cast(t, d) {
                Some(v) => Binding::Def(v, v.binder().and_then(|k| self.bind(k, &mut binds))),
                None => {
                    let destructure = ast::LetDestructure::cast(t, d);
                    let pat = match destructure.and_then(|p| p.pattern()) {
                        Some(p) => self.pattern(p, &mut binds),
                        None => self.push_pat(PatKind::Error, at),
                    };
                    Binding::Destructure(destructure, pat)
                }
            };
            nodes.push((d, binding));
            for &(_, _, l) in &binds[before..] {
                self.let_node_of.insert(l, (frame, n as u32));
                owned.push(l);
            }
        }
        self.enter(&binds);

        let mut defs: Vec<LetDef> = Vec::with_capacity(nodes.len());
        for (n, &(d, binding)) in nodes.iter().enumerate() {
            self.let_frames[frame as usize].current = Some(n as u32);
            defs.push(match binding {
                Binding::Def(v, local) => {
                    let annotation = v.annotation().and_then(|a| self.annotation(a));
                    // A local function's body is delayed for the top-level cycle check.
                    let (params, body) = self.function(d, v.has_params());
                    if let Some(l) = local {
                        let (name, name_at) = self.hir.locals[l];
                        self.check_annotation(annotation, params.len as usize, name, name_at);
                    }
                    LetDef { local, pattern: None, params, body, annotation, group_end: false }
                }
                Binding::Destructure(destructure, pattern) => {
                    let body = self.expr_or_error(destructure.and_then(|p| p.body()), at);
                    LetDef {
                        local: None,
                        pattern: Some(pattern),
                        params: Range::default(),
                        body,
                        annotation: None,
                        group_end: false,
                    }
                }
            });
        }
        let frame_data = self.let_frames.pop().expect("pushed above");
        for l in owned {
            self.let_node_of.remove(&l);
        }

        // Cycles (`detectCycles`): a cycle may run only through functions.
        // What one needs comes before it, in the order written.
        let mut deps = frame_data.deps;
        deps.iter_mut().for_each(|d| d.sort_unstable());
        let sccs = graph::sccs(&deps);
        let mut ids = Vec::with_capacity(defs.len());
        for (c, scc) in sccs.iter().enumerate() {
            if sccs.cyclic(c)
                && let Some(&bad) = scc.iter().find(|&&i| defs[i as usize].params.len == 0)
            {
                let bad = bad as usize;
                let at = match defs[bad].local {
                    Some(l) => self.hir.locals[l].1,
                    None => self.c.tree.extent(nodes[bad].0),
                };
                self.names(codes::CYCLIC_VALUE, at, messages::CYCLIC_LET);
            }
            for (k, &i) in scc.iter().enumerate() {
                let mut def = defs[i as usize];
                def.group_end = k + 1 == scc.len();
                ids.push(self.hir.let_defs.push(def).0);
            }
        }
        self.hir.push_extra(ids)
    }

    // ---- operators ----

    /// Resolves an operator (`Env.findBinop`): only imported operators are in scope, never the
    /// module's own `infix` declarations (`Local.add` leaves binops alone; nuni/core's `List`
    /// uses `::` only in patterns).
    /// `symbol` is the operator's ([`Lower::op_symbol`]), `at` its extent.
    fn operator(&mut self, symbol: Option<Symbol>, at: ByteRange) -> Option<Op> {
        let Some(op) = symbol else {
            let msg = messages::unknown_operator(self.text(super::NO_NAME));
            self.names(codes::UNKNOWN_OPERATOR, at, msg);
            return None;
        };
        // Resolved first: the error arms need `self` back.
        let found = match self.foreign.binop(op) {
            super::env::BinopLookup::Found(b) => {
                Ok(Op { func: b.func, assoc: b.assoc, prec: b.prec, at })
            }
            super::env::BinopLookup::Missing => Err(false),
            super::env::BinopLookup::Ambiguous => Err(true),
        };
        match found {
            Ok(found) => Some(found),
            Err(false) => {
                let msg = messages::unknown_operator(self.text(op));
                self.names(codes::UNKNOWN_OPERATOR, at, msg);
                None
            }
            Err(true) => {
                let msg = messages::ambiguous_operator(self.text(op));
                self.names(codes::AMBIGUOUS_NAME, at, msg);
                None
            }
        }
    }

    /// A use of the module's own top-level value `item`, recorded as a dependency of the
    /// definition being lowered (outside any lambda, also as one its value needs first). A
    /// method is no dependency: its instances are reached through it at its type.
    fn own_value(&mut self, item: ItemRef) -> GlobalRef {
        let def = DefIndex(item.index());
        if item.kind() == ItemKind::Value
            && def.index() < self.hir.defs.len()
            && let Some(cur) = self.current
        {
            self.deps[cur].0.push(def);
            if self.lambda_depth == 0 {
                self.deps[cur].1.push(def);
            }
        }
        GlobalRef { module: self.c.module, item }
    }

    /// An operator chain, grouped by precedence and associativity (`runBinopStepper`), as
    /// nested calls of each operator's function. Iterative: chains may be very long.
    fn binops(&mut self, b: ast::EBinOps, at: ByteRange) -> ExprId {
        let t = self.c.tree;
        let (mut operand_nodes, mut op_nodes) = (self.take(), self.take());
        b.operands_into(&mut operand_nodes);
        b.ops_into(&mut op_nodes);
        // In source order: each operand, then the operator after it.
        let mut operands = Vec::with_capacity(operand_nodes.len());
        let mut ops: Vec<Option<Op>> = Vec::with_capacity(op_nodes.len());
        for k in 0..operand_nodes.len().max(op_nodes.len()) {
            if let Some(&e) = operand_nodes.get(k) {
                // What is before `<-` was to be a pattern.
                let named = op_nodes.get(k).is_some_and(|&o| &self.c.source[t.extent(o).as_usize()] == b"<-");
                operands.push(if named { self.error_expr(t.extent(e)) } else { self.expr(e) });
            }
            if let Some(&o) = op_nodes.get(k) {
                let op = ast::Operator::cast(t, o).expect("an operator");
                let symbol = self.op_symbol(|v| op.ops_into(v));
                ops.push(self.operator(symbol, t.extent(o)));
            }
        }
        self.give(operand_nodes);
        self.give(op_nodes);
        if ops.iter().any(Option::is_none) || operands.len() != ops.len() + 1 {
            return self.error_expr(at);
        }
        let mut out: Vec<ExprId> = vec![operands[0]];
        let mut stack: Vec<Op> = Vec::new();
        for (op, &e) in ops.into_iter().flatten().zip(&operands[1..]) {
            while let Some(&top) = stack.last() {
                let reduce = top.prec > op.prec
                    || (top.prec == op.prec && top.assoc == Assoc::Left && op.assoc == Assoc::Left);
                if reduce {
                    self.reduce(&mut out, &mut stack);
                } else if top.prec == op.prec
                    && !(top.assoc == Assoc::Right && op.assoc == Assoc::Right)
                {
                    let src = |a: ByteRange| {
                        String::from_utf8_lossy(&self.c.source[a.as_usize()]).into_owned()
                    };
                    let msg = messages::infix_conflict(&src(top.at), &src(op.at));
                    self.names(codes::INFIX_CONFLICT, at, msg);
                    return self.error_expr(at);
                } else {
                    break;
                }
            }
            stack.push(op);
            out.push(e);
        }
        while !stack.is_empty() {
            self.reduce(&mut out, &mut stack);
        }
        out.pop().expect("one expression remains")
    }

    fn reduce(&mut self, out: &mut Vec<ExprId>, stack: &mut Vec<Op>) {
        let op = stack.pop().expect("an operator");
        let r = out.pop().expect("a right operand");
        let l = out.pop().expect("a left operand");
        let func = self.push_expr(ExprKind::Global(op.func), op.at);
        let args = self.hir.push_extra([l.0, r.0]);
        let span = self.hir.expr_span[l].to(self.hir.expr_span[r]);
        out.push(self.push_expr(ExprKind::Call { func, args }, span));
    }
}
