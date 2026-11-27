//! Expressions and patterns (`Canonicalize/Expression.hs`, `Canonicalize/Pattern.hs`).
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
use nuni_base::{Idx, Symbol, codes};
use nuni_ir::{
    AnnId, AnnKind, Assoc, DefIndex, ExprId, ExprKind, GlobalRef, ItemKind, LetDef, Literal,
    LocalId, PatId, PatKind, Range, TypeView,
};
use nuni_syntax::ast;
use nuni_syntax::{NodeId, SyntaxKind, TokenKind};

use super::Lower;

/// One `let` being canonicalized: per binding, the bindings its body uses.
pub(super) struct LetFrame {
    deps: Vec<Vec<u32>>,
    /// The binding whose body is being canonicalized.
    current: Option<u32>,
}

/// A name a pattern binds.
type Bind = (Symbol, (u32, u32), LocalId);

/// An operator in a chain.
#[derive(Clone, Copy)]
pub(super) struct Op {
    func: GlobalRef,
    assoc: Assoc,
    prec: u8,
    at: (u32, u32),
}

impl Lower<'_> {
    pub(super) fn push_expr(&mut self, kind: ExprKind, at: (u32, u32)) -> ExprId {
        self.hir.expr_span.push(at);
        self.hir.exprs.push(kind)
    }

    pub(super) fn error_expr(&mut self, at: (u32, u32)) -> ExprId {
        self.push_expr(ExprKind::Error, at)
    }

    fn push_pat(&mut self, kind: PatKind, at: (u32, u32)) -> PatId {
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
                let msg = format!("the name `{}` is bound more than once here", self.text(name));
                self.names(codes::DUPLICATE_PARAMETER, at, msg);
            } else if self.in_scope.get(&name).is_some_and(|b| !b.is_empty())
                || self.top.contains_key(&name)
            {
                let msg = format!(
                    "the name `{}` is first defined elsewhere; shadowing is not allowed",
                    self.text(name)
                );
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
        let at = self.node_bytes(id);
        let kind = t.node(id).kind;
        let k = match kind {
            SyntaxKind::PVar => match self.first_sig(id).and_then(|tok| self.bind(tok, binds)) {
                Some(l) => PatKind::Var(l),
                None => PatKind::Error,
            },
            SyntaxKind::PAnything => PatKind::Anything,
            SyntaxKind::PUnit => PatKind::Unit,
            SyntaxKind::PLiteral => {
                // The literal is the last significant token (after a `-` for a negative one).
                let lit = t.last_significant(id).and_then(|k| match t.tokens.kind[k as usize] {
                    TokenKind::Int => Some(Literal::Int),
                    TokenKind::String | TokenKind::MultiString => Some(Literal::String),
                    TokenKind::Char => Some(Literal::Char),
                    TokenKind::Float => Some(Literal::Float),
                    _ => None,
                });
                lit.map_or(PatKind::Error, PatKind::Literal)
            }
            SyntaxKind::PParen => match self.first_child(id).as_ref() {
                Some(&inner) => return self.pattern(inner, binds),
                None => PatKind::Error,
            },
            SyntaxKind::PTuple => {
                let kids = self.kids(id);
                let parts: Vec<PatId> = kids.iter().map(|&c| self.pattern(c, binds)).collect();
                self.give(kids);
                if parts.len() > 3 {
                    let msg = "a tuple has at most three parts; use a record".to_owned();
                    self.names(codes::TUPLE_TOO_LARGE, at, msg);
                    PatKind::Error
                } else {
                    PatKind::Tuple(self.hir.push_extra(parts.into_iter().map(|p| p.0)))
                }
            }
            SyntaxKind::PList => {
                let kids = self.kids(id);
                let parts: Vec<PatId> = kids.iter().map(|&c| self.pattern(c, binds)).collect();
                self.give(kids);
                PatKind::List(self.hir.push_extra(parts.into_iter().map(|p| p.0)))
            }
            SyntaxKind::PCons => {
                // `a :: b :: c` is `a :: (b :: c)`.
                let kids = self.kids(id);
                let parts: Vec<PatId> = kids.iter().map(|&c| self.pattern(c, binds)).collect();
                self.give(kids);
                let mut parts = parts;
                let Some(mut rest) = parts.pop() else { return self.push_pat(PatKind::Error, at) };
                while let Some(head) = parts.pop() {
                    let span = (self.hir.pat_span[head].0, at.1);
                    rest = self.push_pat(PatKind::Cons(head, rest), span);
                }
                return rest;
            }
            SyntaxKind::PAs => {
                let inner = match self.first_child(id).as_ref() {
                    Some(&c) => self.pattern(c, binds),
                    None => self.push_pat(PatKind::Error, at),
                };
                let name = self.own_token(id, TokenKind::LowerName);
                match name.and_then(|k| self.bind(k, binds)) {
                    Some(l) => PatKind::Alias(inner, l),
                    None => PatKind::Error,
                }
            }
            SyntaxKind::PRecord => {
                let toks: Vec<u32> = self
                    .own_tokens(id)
                    .into_iter()
                    .filter(|&k| t.tokens.kind[k as usize] == TokenKind::LowerName)
                    .collect();
                let locals: Vec<u32> =
                    toks.into_iter().filter_map(|k| self.bind(k, binds)).map(|l| l.0).collect();
                PatKind::Record(self.hir.push_extra(locals))
            }
            SyntaxKind::PCtor => return self.ctor_pattern(id, at, binds),
            _ => PatKind::Error,
        };
        self.push_pat(k, at)
    }

    /// `Ctor p…` (`canonicalizeCtor`): arity, and no record-alias constructor.
    fn ctor_pattern(&mut self, id: NodeId, at: (u32, u32), binds: &mut Vec<Bind>) -> PatId {
        let kids = self.kids(id);
        let args: Vec<PatId> = kids.iter().map(|&c| self.pattern(c, binds)).collect();
        self.give(kids);
        let Some(tok) = self.first_sig(id) else { return self.push_pat(PatKind::Error, at) };
        let Some((qual, name)) = self.sym_of(tok) else { return self.push_pat(PatKind::Error, at) };
        let name_at = self.token_bytes(tok);
        let Some(g) = self.find_ctor(qual, name, name_at) else {
            return self.push_pat(PatKind::Error, at);
        };
        if g.item.kind() == ItemKind::Alias {
            let msg = format!(
                "`{}` is a record's constructor: records are matched with `{{ … }}`",
                self.text(name)
            );
            self.names(codes::PATTERN_RECORD_CTOR, at, msg);
            return self.push_pat(PatKind::Error, at);
        }
        let arity = self.ctor_arity(g);
        if arity != args.len() {
            let msg = format!(
                "the `{}` constructor takes {arity} argument{}, but this pattern gives it {}",
                self.text(name),
                if arity == 1 { "" } else { "s" },
                args.len()
            );
            self.names(codes::PATTERN_ARITY, at, msg);
            return self.push_pat(PatKind::Error, at);
        }
        // As for a constructor expression: the module's own, with covered argument types.
        if g.module != self.c.module || !self.ctor_args_in_subset(g.item.index()) {
            self.unsupported_at(at);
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
        at: (u32, u32),
    ) -> Option<GlobalRef> {
        match qual {
            None => match self.top_ctors.get(&name) {
                Some(&item) => Some(GlobalRef { module: self.c.module, item }),
                None => {
                    let l = self.foreign.exposed(super::env::Ns::Ctors, name);
                    self.report_lookup("constructor", None, name, at, l)
                }
            },
            Some(q) => {
                let l = self.foreign.qualified(super::env::Ns::Ctors, q, name);
                self.report_lookup("constructor", qual, name, at, l)
            }
        }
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
    pub(super) fn function(&mut self, id: NodeId, delayed: bool) -> (Range, ExprId) {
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
                let at = self.node_bytes(id);
                self.error_expr(at)
            }
        };
        self.lambda_depth -= u32::from(delayed);
        self.exit_scope(mark);
        (self.hir.push_extra(params.into_iter().map(|p| p.0)), body)
    }

    /// Whether an annotation has fewer arrows than `params`, after expanding aliases
    /// (`gatherTypedArgs`, `AnnotationTooShort`).
    pub(super) fn annotation_too_short(&self, ann: AnnId, params: usize) -> bool {
        if params == 0 {
            return false;
        }
        // Enough arrows written: no alias needs expanding (the common case, without a table).
        let mut arrows = 0;
        let mut a = ann;
        while let AnnKind::Arrow(_, r) = self.hir.anns[a] {
            arrows += 1;
            a = r;
        }
        if arrows >= params {
            return false;
        }
        let mut b = crate::types::TypeBuilder::new(
            &self.hir,
            &self.foreign.interfaces,
            self.c.module,
            self.c.interner,
            self.c.canonical,
        );
        let mut ty = b.ann(ann);
        for _ in 0..params {
            let d = b.dealias(ty);
            match b.table().view(d) {
                TypeView::Fn(_, r) => ty = r,
                TypeView::Error => return false,
                _ => return true,
            }
        }
        false
    }

    /// Checks a definition's annotation against its parameters.
    pub(super) fn check_annotation(
        &mut self,
        ann: Option<AnnId>,
        params: usize,
        name: Symbol,
        at: (u32, u32),
    ) {
        if let Some(a) = ann
            && self.annotation_too_short(a, params)
        {
            let msg = format!(
                "the annotation of `{}` says it takes fewer arguments than it is defined with",
                self.text(name)
            );
            self.names(codes::ANNOTATION_TOO_SHORT, at, msg);
        }
    }

    // ---- expressions ----

    /// A variable or constructor reference (`findVar`, `findVarQual`, `findCtor`).
    fn var(&mut self, tok: u32, at: (u32, u32)) -> ExprId {
        let t = self.c.tree;
        let kind = t.tokens.kind[tok as usize];
        let Some((qual, name)) = self.sym_of(tok) else { return self.error_expr(at) };
        let upper = matches!(kind, TokenKind::UpperName | TokenKind::QualUpper);
        if upper {
            // The module's own union and record-alias constructors are typed (M4 CP2, CP4);
            // other modules' arrive with imports (CP5).
            return match self.find_ctor(qual, name, at) {
                Some(g) => {
                    // Its argument types must be ones inference covers too (an uncovered
                    // argument would be poison, unifying with anything).
                    let covered = g.module == self.c.module
                        && match g.item.kind() {
                            ItemKind::Ctor => self.ctor_args_in_subset(g.item.index()),
                            ItemKind::Alias => self.alias_in_subset(g.item.index()),
                            _ => false,
                        };
                    if !covered {
                        self.unsupported_at(at);
                    }
                    self.push_expr(ExprKind::Global(g), at)
                }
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
                let i = item.index() as usize;
                if i < self.hir.defs.len() {
                    let def = DefIndex::from_usize(i);
                    if let Some(cur) = self.current {
                        self.deps[cur].0.push(def);
                        if self.lambda_depth == 0 {
                            self.deps[cur].1.push(def);
                        }
                    }
                } else {
                    // A port or an effect function: typed in milestone 4.
                    self.unsupported_at(at);
                }
                let r = GlobalRef { module: self.c.module, item };
                return self.push_expr(ExprKind::Global(r), at);
            }
        }
        if let Some(q) = qual {
            let l = self.foreign.qualified(super::env::Ns::Values, q, name);
            if matches!(l, super::env::Lookup::Missing)
                && self.c.kernel
                && self.text(q).starts_with("Elm.Kernel.")
            {
                return self.push_expr(ExprKind::Kernel(q, name), at);
            }
            return match self.report_lookup("variable", qual, name, at, l) {
                Some(g) => {
                    self.unsupported_at(at);
                    self.push_expr(ExprKind::Global(g), at)
                }
                None => self.error_expr(at),
            };
        }
        let l = self.foreign.exposed(super::env::Ns::Values, name);
        match self.report_lookup("variable", None, name, at, l) {
            Some(g) => {
                // Another module's value: typed in milestone 4.
                self.unsupported_at(at);
                self.push_expr(ExprKind::Global(g), at)
            }
            None => self.error_expr(at),
        }
    }

    fn exprs(&mut self, nodes: &[NodeId]) -> Range {
        let ids: Vec<ExprId> = nodes.iter().map(|&c| self.expr(c)).collect();
        self.hir.push_extra(ids.into_iter().map(|e| e.0))
    }

    pub(super) fn expr(&mut self, id: NodeId) -> ExprId {
        let t = self.c.tree;
        let at = self.node_bytes(id);
        match t.node(id).kind {
            SyntaxKind::ELiteral => {
                let tok = self.first_sig(id).expect("literal token");
                let lit = match t.tokens.kind[tok as usize] {
                    TokenKind::Int => Literal::Int,
                    TokenKind::Float => Literal::Float,
                    TokenKind::String | TokenKind::MultiString => Literal::String,
                    TokenKind::Char => Literal::Char,
                    _ => Literal::Unit,
                };
                self.push_expr(ExprKind::Literal(lit), at)
            }
            SyntaxKind::EVar => {
                let tok = self.first_sig(id).expect("variable token");
                self.var(tok, at)
            }
            SyntaxKind::ELambda => {
                let (params, body) = self.function(id, true);
                self.push_expr(ExprKind::Lambda { params, body }, at)
            }
            SyntaxKind::ECall => {
                let mut parts = self.take();
                ast::ECall::cast(t, id).expect("kind checked").parts_into(&mut parts);
                let func = self.expr(parts[0]);
                let args: Vec<ExprId> = parts[1..].iter().map(|&c| self.expr(c)).collect();
                self.give(parts);
                let args = self.hir.push_extra(args.into_iter().map(|a| a.0));
                self.push_expr(ExprKind::Call { func, args }, at)
            }
            SyntaxKind::EParen => match ast::EParen::cast(t, id).and_then(|p| p.inner()) {
                Some(inner) => self.expr(inner),
                None => self.error_expr(at),
            },
            SyntaxKind::EUnit => self.push_expr(ExprKind::Literal(Literal::Unit), at),
            SyntaxKind::Missing | SyntaxKind::Error | SyntaxKind::EGlsl => self.error_expr(at),
            kind => {
                // Negation, lists, tuples, `if`, `case` (M4 CP2), `let` (CP3) and records (CP4)
                // are typed; operators arrive with imports (CP5; M3-D5 until then).
                if !matches!(
                    kind,
                    SyntaxKind::ENegate
                        | SyntaxKind::EList
                        | SyntaxKind::ETuple
                        | SyntaxKind::EIf
                        | SyntaxKind::ECase
                        | SyntaxKind::ELet
                        | SyntaxKind::ERecord
                        | SyntaxKind::ERecordUpdate
                        | SyntaxKind::EAccess
                        | SyntaxKind::EAccessor
                ) {
                    self.unsupported_at(at);
                }
                match kind {
                    SyntaxKind::ENegate => match self.first_child(id).as_ref() {
                        Some(&e) => {
                            let e = self.expr(e);
                            self.push_expr(ExprKind::Negate(e), at)
                        }
                        None => self.error_expr(at),
                    },
                    SyntaxKind::EList => {
                        let kids = self.kids(id);
                        let r = self.exprs(&kids);
                        self.give(kids);
                        self.push_expr(ExprKind::List(r), at)
                    }
                    SyntaxKind::ETuple => {
                        let parts = t.children(id);
                        let r = self.exprs(&parts);
                        if parts.len() > 3 {
                            let msg = "a tuple has at most three parts; use a record".to_owned();
                            self.names(codes::TUPLE_TOO_LARGE, at, msg);
                            return self.error_expr(at);
                        }
                        self.push_expr(ExprKind::Tuple(r), at)
                    }
                    SyntaxKind::ERecord => {
                        let fields = self.fields(id);
                        self.push_expr(ExprKind::Record(fields), at)
                    }
                    SyntaxKind::ERecordUpdate => {
                        let record = match self.own_token(id, TokenKind::LowerName) {
                            Some(k) => {
                                let a = self.token_bytes(k);
                                self.var(k, a)
                            }
                            None => self.error_expr(at),
                        };
                        let fields = self.fields(id);
                        self.push_expr(ExprKind::Update { record, fields }, at)
                    }
                    SyntaxKind::EAccess => {
                        let record = match self.first_child(id).as_ref() {
                            Some(&r) => self.expr(r),
                            None => self.error_expr(at),
                        };
                        match self.field_name(id) {
                            Some(field) => self.push_expr(ExprKind::Access { record, field }, at),
                            None => self.error_expr(at),
                        }
                    }
                    SyntaxKind::EAccessor => match self.field_name(id) {
                        Some(f) => self.push_expr(ExprKind::Accessor(f), at),
                        None => self.error_expr(at),
                    },
                    SyntaxKind::EIf => {
                        let parts = t.children(id);
                        let ids: Vec<ExprId> = parts.iter().map(|&c| self.expr(c)).collect();
                        // (condition, branch) pairs and a final `else`: an odd count. Recovery
                        // can leave an `if` short (a syntax error already rejects the module).
                        if ids.len() % 2 == 0 {
                            return self.error_expr(at);
                        }
                        let Some((&otherwise, pairs)) = ids.split_last() else {
                            return self.error_expr(at);
                        };
                        let branches = self.hir.push_extra(pairs.iter().map(|e| e.0));
                        self.push_expr(ExprKind::If { branches, otherwise }, at)
                    }
                    SyntaxKind::ECase => self.case(id, at),
                    SyntaxKind::ELet => self.let_expr(id, at),
                    SyntaxKind::EBinOps => self.binops(id, at),
                    SyntaxKind::EOperatorRef => match self.operator(id) {
                        Some(op) => self.push_expr(ExprKind::Global(op.func), at),
                        None => self.error_expr(at),
                    },
                    _ => self.error_expr(at),
                }
            }
        }
    }

    /// `f = e, …` of a record or an update: each field once (`Dups.checkFields`).
    fn fields(&mut self, id: NodeId) -> Range {
        let t = self.c.tree;
        let mut seen: HashSet<Symbol> = HashSet::default();
        let mut pairs = Vec::new();
        for f in t.children(id).into_iter().filter(|&f| t.node(f).kind == SyntaxKind::EField) {
            let Some(k) = self.first_sig(f) else { continue };
            let Some((_, name)) = self.sym_of(k) else { continue };
            let value = match self.first_child(f).as_ref() {
                Some(&e) => self.expr(e),
                None => {
                    let a = self.node_bytes(f);
                    self.error_expr(a)
                }
            };
            if !seen.insert(name) {
                let msg = format!("the field `{}` is given twice", self.text(name));
                self.names(codes::DUPLICATE_FIELD, self.token_bytes(k), msg);
                continue;
            }
            pairs.push(name.as_u32());
            pairs.push(value.0);
        }
        self.hir.push_extra(pairs)
    }

    fn case(&mut self, id: NodeId, at: (u32, u32)) -> ExprId {
        let t = self.c.tree;
        let kids = t.children(id);
        let Some((&scrutinee, branches)) = kids.split_first() else { return self.error_expr(at) };
        let scrutinee = self.expr(scrutinee);
        let mut pairs = Vec::new();
        for &b in branches.iter().filter(|&&b| t.node(b).kind == SyntaxKind::CaseBranch) {
            let parts = t.children(b);
            let mark = self.scope.len();
            let mut binds = Vec::new();
            let pat = match parts.first() {
                Some(&p) => self.pattern(p, &mut binds),
                None => self.push_pat(PatKind::Error, at),
            };
            self.enter(&binds);
            let body = match parts.get(1) {
                Some(&e) => self.expr(e),
                None => self.error_expr(at),
            };
            self.exit_scope(mark);
            pairs.push(pat.0);
            pairs.push(body.0);
        }
        let branches = self.hir.push_extra(pairs);
        self.push_expr(ExprKind::Case { scrutinee, branches }, at)
    }

    /// `let … in body` (`canonicalizeLet`).
    fn let_expr(&mut self, id: NodeId, at: (u32, u32)) -> ExprId {
        let t = self.c.tree;
        let kids = t.children(id);
        let decls: Vec<NodeId> = kids
            .iter()
            .copied()
            .filter(|&c| {
                matches!(t.node(c).kind, SyntaxKind::ValueDecl | SyntaxKind::LetDestructure)
            })
            .collect();
        let body_node = kids.iter().copied().rfind(|&c| {
            !matches!(t.node(c).kind, SyntaxKind::ValueDecl | SyntaxKind::LetDestructure)
        });
        let mark = self.scope.len();
        let frame = self.let_frames.len() as u32;
        self.let_frames.push(LetFrame { deps: vec![Vec::new(); decls.len()], current: None });

        // The bindings: every definition's name and every destructuring's names, checked
        // together, in scope for every body.
        let mut binds = Vec::new();
        let mut nodes: Vec<(NodeId, Option<LocalId>, Option<PatId>)> = Vec::new();
        let mut owned: Vec<LocalId> = Vec::new();
        for (n, &d) in decls.iter().enumerate() {
            let before = binds.len();
            if t.node(d).kind == SyntaxKind::ValueDecl {
                let local = self.first_sig(d).and_then(|k| self.bind(k, &mut binds));
                nodes.push((d, local, None));
            } else {
                let pat = match self.first_child(d).as_ref() {
                    Some(&p) => self.pattern(p, &mut binds),
                    None => self.push_pat(PatKind::Error, at),
                };
                nodes.push((d, None, Some(pat)));
            }
            for &(_, _, l) in &binds[before..] {
                self.let_node_of.insert(l, (frame, n as u32));
                owned.push(l);
            }
        }
        self.enter(&binds);

        let mut defs: Vec<LetDef> = Vec::with_capacity(nodes.len());
        let mut no_params: Vec<bool> = Vec::with_capacity(nodes.len());
        for (n, &(d, local, pat)) in nodes.iter().enumerate() {
            self.let_frames[frame as usize].current = Some(n as u32);
            match pat {
                None => {
                    let ann = ast::ValueDecl::cast(t, d).and_then(|v| v.annotation());
                    let annotation = ann.and_then(|a| self.annotation(a.syntax().id()));
                    if let Some(a) = annotation
                        && !self.ann_in_subset(a)
                    {
                        let at = self.hir.ann_span[a];
                        self.unsupported_at(at);
                    }
                    let nparams = {
                        let mut ps = self.take();
                        if let Some(v) = ast::ValueDecl::cast(t, d) {
                            v.params_into(&mut ps);
                        }
                        let n = ps.len();
                        self.give(ps);
                        n
                    };
                    // A local function's body is delayed for the top-level cycle check.
                    let (params, body) = self.function(d, nparams > 0);
                    if let Some(l) = local {
                        let (name, name_at) = self.hir.locals[l];
                        self.check_annotation(annotation, nparams, name, name_at);
                    }
                    no_params.push(nparams == 0);
                    defs.push(LetDef {
                        local,
                        pattern: None,
                        params,
                        body,
                        annotation,
                        group_end: false,
                    });
                }
                Some(p) => {
                    let body = match t.children(d).get(1) {
                        Some(&e) => self.expr(e),
                        None => self.error_expr(at),
                    };
                    no_params.push(true);
                    defs.push(LetDef {
                        local: None,
                        pattern: Some(p),
                        params: Range::default(),
                        body,
                        annotation: None,
                        group_end: false,
                    });
                }
            }
        }
        let frame_data = self.let_frames.pop().expect("pushed above");
        for l in owned {
            self.let_node_of.remove(&l);
        }

        // Cycles (`detectCycles`): a cycle may run only through functions.
        let edges: Vec<Vec<usize>> =
            frame_data.deps.iter().map(|d| d.iter().map(|&n| n as usize).collect()).collect();
        let sccs = super::tarjan(defs.len(), &edges);
        let mut ids = Vec::with_capacity(defs.len());
        for scc in &sccs {
            let cyclic = scc.len() > 1 || edges[scc[0]].contains(&scc[0]);
            if cyclic && let Some(&bad) = scc.iter().find(|&&i| no_params[i]) {
                let at = match defs[bad].local {
                    Some(l) => self.hir.locals[l].1,
                    None => self.node_bytes(nodes[bad].0),
                };
                let msg =
                    "these `let` definitions refer to each other without a function in between: \
                           the value would never be computed"
                        .to_owned();
                self.names(codes::CYCLIC_VALUE, at, msg);
            }
            for (k, &i) in scc.iter().enumerate() {
                let mut def = defs[i];
                def.group_end = k + 1 == scc.len();
                ids.push(self.hir.let_defs.push(def).0);
            }
        }
        let body = match body_node {
            Some(b) => self.expr(b),
            None => self.error_expr(at),
        };
        self.exit_scope(mark);
        let defs = self.hir.push_extra(ids);
        self.push_expr(ExprKind::Let { defs, body }, at)
    }

    // ---- operators ----

    /// Resolves an operator (`Env.findBinop`): only imported operators are in scope, never the
    /// module's own `infix` declarations (`Local.add` leaves binops alone; elm/core's `List`
    /// uses `::` only in patterns).
    fn operator(&mut self, id: NodeId) -> Option<Op> {
        let Some(op) = self.op_symbol(id) else {
            let at = self.node_bytes(id);
            self.names(codes::UNKNOWN_OPERATOR, at, "there is no such operator".to_owned());
            return None;
        };
        let at = self.node_bytes(id);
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
                let msg = format!("I cannot find a `{}` operator", self.text(op));
                self.names(codes::UNKNOWN_OPERATOR, at, msg);
                None
            }
            Err(true) => {
                let msg = format!("the `{}` operator is ambiguous", self.text(op));
                self.names(codes::AMBIGUOUS_NAME, at, msg);
                None
            }
        }
    }

    /// An operator chain, grouped by precedence and associativity (`runBinopStepper`), as
    /// nested calls of each operator's function. Iterative: chains may be very long.
    fn binops(&mut self, id: NodeId, at: (u32, u32)) -> ExprId {
        let t = self.c.tree;
        let mut operands = Vec::new();
        let mut ops: Vec<Option<Op>> = Vec::new();
        let kids = self.kids(id);
        for &c in &kids {
            if t.node(c).kind == SyntaxKind::Operator {
                ops.push(self.operator(c));
            } else {
                operands.push(self.expr(c));
            }
        }
        self.give(kids);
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
                    let src = |a: (u32, u32)| {
                        String::from_utf8_lossy(&self.c.source[a.0 as usize..a.1 as usize])
                            .into_owned()
                    };
                    let msg = format!(
                        "`{}` and `{}` have the same precedence but cannot be grouped: \
                         add parentheses",
                        src(top.at),
                        src(op.at)
                    );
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

    /// The field of `r.field` or `.field`: the node's own lower name.
    fn field_name(&self, id: NodeId) -> Option<Symbol> {
        self.own_token(id, TokenKind::LowerName).and_then(|k| self.sym_of(k)).map(|s| s.1)
    }

    fn reduce(&mut self, out: &mut Vec<ExprId>, stack: &mut Vec<Op>) {
        let op = stack.pop().expect("an operator");
        let r = out.pop().expect("a right operand");
        let l = out.pop().expect("a left operand");
        let func = self.push_expr(ExprKind::Global(op.func), op.at);
        let args = self.hir.push_extra([l.0, r.0]);
        let span = (self.hir.expr_span[l].0, self.hir.expr_span[r].1);
        out.push(self.push_expr(ExprKind::Call { func, args }, span));
    }
}
