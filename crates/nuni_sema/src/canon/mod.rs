//! Canonicalization: the CST of one module to its HIR (`Canonicalize/*.hs`).
//!
//! Resolves every name against the module's own declarations and its imports' interfaces
//! ([`env`]), checks the rules Elm checks in its Names phase, and orders the definitions for
//! inference. Annotations arrive inside their definitions: the parser pairs them, since a
//! mismatch is a *syntax* error in Elm (`Parse/Declaration.hs:107`).
//!
//! The rules, as in elm 0.19.1, each a Names error:
//! - imports: an `exposing` entry the module does not expose, a constructor named as a type,
//!   `Alias(..)` (`Environment/Foreign.hs`);
//! - declarations: a value, type or constructor defined twice; type parameters repeated, a
//!   union using a variable it does not declare, an alias whose variables differ from its
//!   parameters, aliases that refer to themselves (`Environment/Local.hs`);
//! - types: unknown or ambiguous types, wrong arity, a record field twice, tuples of more
//!   than three (`Type.hs`); ports (`Effects.hs`, [`decls`]);
//! - values: a parameter or lambda binder may not shadow a local or a top-level name
//!   (`Environment.hs:140`, `addLocalBoth`), nor repeat within one pattern list; unknown or
//!   ambiguous names;
//! - `exposing` may list only defined names, each once (`Module.hs:225-277`).
//!
//! Definition order (`Canonicalize/Module.hs:70-117,187-202`): strongly connected components
//! over *all* references give the inference order (Tarjan, dependencies first). Each cyclic
//! component is split again using only *direct* references, those not under a lambda, and
//! only from zero-parameter definitions; a cycle there would never terminate (CYCLIC VALUE).
//!
//! Expressions and patterns beyond milestone 1's (literals, variables, lambdas, calls) come in
//! checkpoint 6: such a definition is marked [`Def::unsupported`] and its body is not walked,
//! so it has no Names diagnostics from there (plan M3-D5).

mod decls;
pub(crate) mod env;

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};

use nuni_base::{Diagnostic, Idx, IndexVec, Phase, Span, Symbol, codes};
use nuni_ir::{
    AnnId, AnnKind, Def, DefIndex, ExprId, ExprKind, GlobalRef, Hir, ItemKind, ItemRef, Literal,
    LocalId, PatId, PatKind, Range,
};
use nuni_syntax::ast::{self, Syntax};
use nuni_syntax::{NodeId, SyntaxKind, TokenKind};

use crate::ModuleInput;
use env::{Foreign, Lookup};

/// The symbol of a name the source does not give one (a nameless declaration, `(..)`).
pub(crate) const NO_NAME: Symbol = Symbol::from_raw(u32::MAX);

pub(crate) struct Lower<'a> {
    c: &'a ModuleInput<'a>,
    hir: Hir,
    diags: Vec<Diagnostic>,
    foreign: Foreign<'a>,
    /// The module's own top-level values (definitions, then ports and effect functions).
    top: HashMap<Symbol, ItemRef>,
    /// Its own types: `ItemRef(Union, i)` or `ItemRef(Alias, i)`.
    top_types: HashMap<Symbol, ItemRef>,
    /// Its own constructors: `ItemRef(Ctor, k)`, or `ItemRef(Alias, i)` for a record alias.
    top_ctors: HashMap<Symbol, ItemRef>,
    /// Binders in scope, innermost last, for truncation at scope exit.
    scope: Vec<Symbol>,
    /// The bindings of each name in scope, innermost last: O(1) lookup and shadowing checks.
    in_scope: HashMap<Symbol, Vec<LocalId>>,
    /// Per definition: every top-level it references, and those referenced directly.
    deps: IndexVec<DefIndex, (Vec<DefIndex>, Vec<DefIndex>)>,
    current: Option<DefIndex>,
    lambda_depth: u32,
    /// Scratch child lists for the views' `*_into` helpers, reused across the recursion.
    scratch: Vec<Vec<NodeId>>,
    /// Where the last name lookup landed in `NameSyms` (`get_near`'s cursor).
    name_at: std::cell::Cell<usize>,
    /// Operators already resolved to one operator.
    ops_ok: HashSet<Symbol>,
}

impl<'a> Lower<'a> {
    fn span(&self, (s, e): (u32, u32)) -> Span {
        Span::new(self.c.file, s, e)
    }

    fn names(&mut self, code: nuni_base::DiagCode, at: (u32, u32), msg: String) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Names, code, span, msg));
    }

    /// Marks the current definition as using what inference does not cover yet (M3-D5).
    fn unsupported_at(&mut self, at: (u32, u32)) {
        if let Some(d) = self.current {
            let def = &mut self.hir.defs[d];
            def.unsupported.get_or_insert(at);
        }
    }

    /// The byte range of a node, from its first to its last significant token (trivia
    /// excluded).
    fn node_bytes(&self, id: NodeId) -> (u32, u32) {
        let t = self.c.tree;
        match (t.first_significant(id), t.last_significant(id)) {
            (Some(first), Some(last)) => (t.tokens.range(first).0, t.tokens.range(last).1),
            _ => {
                let at = t.tokens.start[t.node(id).first_token as usize];
                (at, at)
            }
        }
    }

    fn token_bytes(&self, tok: u32) -> (u32, u32) {
        self.c.tree.tokens.range(tok)
    }

    /// The first significant token of a node.
    fn first_sig(&self, id: NodeId) -> Option<u32> {
        self.c.tree.first_significant(id)
    }

    /// The significant tokens of a node that lie in none of its children, in order.
    fn own_tokens(&self, id: NodeId) -> Vec<u32> {
        let t = self.c.tree;
        let n = t.node(id);
        let kids = t.children(id);
        let mut out = Vec::new();
        let mut k = 0;
        let mut tok = n.first_token;
        while tok < n.end_token {
            if let Some(&c) = kids.get(k) {
                let cn = t.node(c);
                if tok >= cn.first_token {
                    tok = cn.end_token;
                    k += 1;
                    continue;
                }
            }
            if !t.tokens.kind[tok as usize].is_trivia()
                && t.tokens.kind[tok as usize] != TokenKind::DocComment
            {
                out.push(tok);
            }
            tok += 1;
        }
        out
    }

    fn sym_of(&self, token: u32) -> Option<(Option<Symbol>, Symbol)> {
        let mut at = self.name_at.get();
        let found = self.c.tree.name_syms.get_near(token, &mut at);
        self.name_at.set(at);
        let (q, n) = found?;
        let q = (q != nuni_syntax::NO_QUALIFIER).then(|| Symbol::from_raw(q));
        Some((q, Symbol::from_raw(n)))
    }

    fn text(&self, s: Symbol) -> &str {
        // A name the source gave no symbol (an operator such as `..`).
        if s == NO_NAME { "?" } else { self.c.interner.resolve(s) }
    }

    /// The symbol of an operator node's run, if the lexer named it: the first named token
    /// of the node (an `Operator` is its run; `(op)` starts with its parenthesis). No
    /// allocation: S5 chains have one operator per term.
    fn op_symbol(&self, id: NodeId) -> Option<Symbol> {
        let t = self.c.tree;
        let (first, last) = (t.first_significant(id)?, t.last_significant(id)?);
        (first..=last).find_map(|k| self.sym_of(k)).map(|s| s.1)
    }

    /// Resolves an operator (`Env.findBinop`): the module's own `infix` declarations, then
    /// the imported ones; the expression itself is checkpoint 6's.
    fn binop(&mut self, id: NodeId) {
        let Some(op) = self.op_symbol(id) else {
            let at = self.node_bytes(id);
            self.names(codes::UNKNOWN_OPERATOR, at, "there is no such operator".to_owned());
            return;
        };
        // A chain repeats its operators: each resolves once (failures are reported each time).
        if self.ops_ok.contains(&op) {
            return;
        }
        if self.hir.binops.iter().any(|b| b.name == op) {
            self.ops_ok.insert(op);
            return;
        }
        let homes = match self.foreign.binops.get(&op).map(Vec::as_slice) {
            None | Some([]) => 0,
            Some(v) if v.iter().all(|&(m, _)| m == v[0].0) => 1,
            Some(_) => 2,
        };
        match homes {
            1 => {
                self.ops_ok.insert(op);
            }
            0 => {
                let at = self.node_bytes(id);
                let msg = format!("I cannot find a `{}` operator", self.text(op));
                self.names(codes::UNKNOWN_OPERATOR, at, msg);
            }
            _ => {
                let at = self.node_bytes(id);
                let msg = format!("the `{}` operator is ambiguous", self.text(op));
                self.names(codes::AMBIGUOUS_NAME, at, msg);
            }
        }
    }

    /// `Q.name` or `name`, for messages.
    fn qualified_text(&self, q: Option<Symbol>, name: Symbol) -> String {
        match q {
            Some(q) => format!("{}.{}", self.text(q), self.text(name)),
            None => self.text(name).to_owned(),
        }
    }

    /// A scratch list from the pool.
    fn take(&mut self) -> Vec<NodeId> {
        self.scratch.pop().unwrap_or_default()
    }

    /// Returns a scratch list to the pool.
    fn give(&mut self, mut v: Vec<NodeId>) {
        v.clear();
        self.scratch.push(v);
    }

    fn report_lookup(
        &mut self,
        what: &str,
        q: Option<Symbol>,
        name: Symbol,
        at: (u32, u32),
        l: Lookup,
    ) -> Option<GlobalRef> {
        match l {
            Lookup::Found(g) => Some(g),
            Lookup::Ambiguous(gs) => {
                let homes: Vec<String> = gs
                    .iter()
                    .map(|g| match self.foreign.interfaces.get(&g.module) {
                        Some(i) => self.text(i.canonical.module).to_owned(),
                        None => "List".to_owned(),
                    })
                    .collect();
                let msg = format!(
                    "`{}` is ambiguous: it could be the {what} of {}",
                    self.qualified_text(q, name),
                    homes.join(" or ")
                );
                self.names(codes::AMBIGUOUS_NAME, at, msg);
                None
            }
            Lookup::Missing => {
                let code = match what {
                    "type" => codes::UNKNOWN_TYPE,
                    "constructor" => codes::UNKNOWN_CTOR,
                    _ => codes::UNBOUND_VARIABLE,
                };
                let msg = format!("I cannot find a `{}` {what}", self.qualified_text(q, name));
                self.names(code, at, msg);
                None
            }
        }
    }

    // ---- top level ----

    fn module(&mut self) {
        let t = self.c.tree;
        let mut header = None;
        let (mut imports, mut values, mut aliases, mut unions, mut ports, mut infixes) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut items = Vec::new();
        Syntax::root(t).children_into(&mut items);
        for child in items {
            match t.node(child).kind {
                SyntaxKind::ModuleHeader => header = Some(child),
                SyntaxKind::Import => imports.push(child),
                SyntaxKind::ValueDecl => values.push(child),
                SyntaxKind::TypeAlias => aliases.push(child),
                SyntaxKind::CustomType => unions.push(child),
                SyntaxKind::PortDecl => ports.push(child),
                SyntaxKind::InfixDecl => infixes.push(child),
                _ => {}
            }
        }
        self.imports(&imports);
        self.declare_types(&unions, &aliases);
        let effects = self.declare_values(&values, &ports, header);
        self.define_types(&unions, &aliases);
        self.infixes(&infixes);

        for (idx, &d) in values.iter().enumerate() {
            let idx = DefIndex::from_usize(idx);
            self.current = Some(idx);
            // An annotation is the definition's own child (`chompMatchingName` in the parser).
            let ann = ast::ValueDecl::cast(t, d).and_then(|v| v.annotation());
            let annotation = ann.and_then(|a| self.annotation(a.syntax().id()));
            if let Some(a) = annotation
                && !self.ann_in_subset(a)
            {
                let at = self.hir.ann_span[a];
                self.unsupported_at(at);
            }
            let (params, body) = self.function(d, false);
            let def = &mut self.hir.defs[idx];
            def.params = params;
            def.body = body;
            def.annotation = annotation;
        }
        self.current = None;

        self.ports(&ports);
        self.effects(effects);
        self.exports(header);
        self.order();
    }

    /// Whether inference handles an annotation (M3-D5): variables, arrows, unit and nullary
    /// unions.
    fn ann_in_subset(&self, a: AnnId) -> bool {
        match self.hir.anns[a] {
            AnnKind::Var(_) | AnnKind::Unit | AnnKind::Error => true,
            AnnKind::Arrow(x, y) => self.ann_in_subset(x) && self.ann_in_subset(y),
            AnnKind::App { head, args } => {
                args.len == 0
                    && self.hir.heads[head as usize].item.kind() == ItemKind::Union
                    && self.hir.heads[head as usize] != GlobalRef::LIST
            }
            AnnKind::Tuple(_) | AnnKind::Record { .. } => false,
        }
    }

    /// The imports, in the driver's order: the default imports, then the written ones. A
    /// kernel import has no interface and brings nothing (`Foreign.hs` `toSafeImports`).
    fn imports(&mut self, written: &[NodeId]) {
        self.foreign = Foreign::new(Some(Symbol::LIST));
        let mut given = self.c.imports.iter();
        for spec in self.c.defaults {
            let Some(imp) = given.next() else { return };
            let Some(iface) = imp.interface else { continue };
            let get = |s: &str| self.c.interner.get(s);
            let prefix = match spec.alias {
                Some(a) => get(a),
                None => Some(iface.canonical.module),
            };
            let mut exposing = Vec::new();
            for &(name, open) in spec.types {
                if let Some(name) = get(name) {
                    exposing.push(env::Exposed::Upper { name, open });
                }
            }
            for op in spec.operators {
                if let Some(op) = get(op) {
                    exposing.push(env::Exposed::Operator(op));
                }
            }
            for (_, p) in self.foreign.import(imp.module, iface, prefix, spec.open, &exposing) {
                self.import_problem(p, (0, 0), spec.module);
            }
        }
        let t = self.c.tree;
        for &node in written {
            let Some(imp) = given.next() else { return };
            let Some(iface) = imp.interface else { continue };
            let alias = t
                .children(node)
                .into_iter()
                .find(|&c| t.node(c).kind == SyntaxKind::ImportAlias)
                .and_then(|a| self.own_tokens(a).into_iter().find_map(|k| self.sym_of(k)))
                .map(|(_, s)| s);
            let prefix = Some(alias.unwrap_or(iface.canonical.module));
            let exposing_node =
                t.children(node).into_iter().find(|&c| t.node(c).kind == SyntaxKind::Exposing);
            let (open, entries) = match exposing_node {
                None => (false, Vec::new()),
                Some(e) => self.exposing_entries(e),
            };
            let list: Vec<env::Exposed> = entries.iter().map(|(e, _)| self.exposed_of(e)).collect();
            let problems = self.foreign.import(imp.module, iface, prefix, open, &list);
            let module = self.text(iface.canonical.module).to_owned();
            for (k, p) in problems {
                self.import_problem(p, entries[k].1, &module);
            }
        }
    }

    fn import_problem(&mut self, p: env::ImportProblem, at: (u32, u32), module: &str) {
        let (code, msg) = match p {
            env::ImportProblem::NotFound => (
                codes::IMPORT_EXPOSING_NOT_FOUND,
                format!("the `{module}` module does not expose this"),
            ),
            env::ImportProblem::CtorByName(union) => (
                codes::IMPORT_CTOR_BY_NAME,
                format!(
                    "this is a constructor of `{}`: import it as `{}(..)`",
                    self.text(union),
                    self.text(union)
                ),
            ),
            env::ImportProblem::OpenAlias => (
                codes::IMPORT_OPEN_ALIAS,
                "a type alias has no constructors to expose with `(..)`".to_owned(),
            ),
        };
        self.names(code, at, msg);
    }

    /// An `exposing` list: whether it is `(..)`, and each entry with its byte range.
    fn exposing_entries(&self, e: NodeId) -> (bool, Vec<Entry_>) {
        let t = self.c.tree;
        let mut out = Vec::new();
        let mut open = false;
        for c in t.children(e) {
            let at = self.node_bytes(c);
            match t.node(c).kind {
                SyntaxKind::ExposeAll => open = true,
                SyntaxKind::ExposedName => {
                    let toks = self.own_tokens(c);
                    let Some((_, name)) = toks.first().and_then(|&k| self.sym_of(k)) else {
                        continue;
                    };
                    let upper = matches!(
                        t.tokens.kind[toks[0] as usize],
                        TokenKind::UpperName | TokenKind::QualUpper
                    );
                    let open = toks.iter().any(|&k| t.tokens.kind[k as usize] == TokenKind::LParen);
                    let span = if open { at } else { self.token_bytes(toks[0]) };
                    out.push((
                        if upper { Entry::Upper(name, open) } else { Entry::Lower(name) },
                        span,
                    ));
                }
                SyntaxKind::ExposedOperator => {
                    // `(..)` names no operator: it is never exposed.
                    out.push((Entry::Operator(self.op_symbol(c).unwrap_or(NO_NAME)), at));
                }
                _ => {}
            }
        }
        (open, out)
    }

    fn exposed_of(&self, e: &Entry) -> env::Exposed {
        match *e {
            Entry::Lower(n) => env::Exposed::Lower(n),
            Entry::Upper(name, open) => env::Exposed::Upper { name, open },
            Entry::Operator(op) => env::Exposed::Operator(op),
        }
    }

    // ---- values ----

    /// Registers the top-level values: definitions, then ports, then an effect manager's
    /// `command`/`subscription` (`Local.hs` `collectVars`); a name defined twice is a clash.
    /// Returns the effect manager's fields, `(key token, type token)`.
    fn declare_values(
        &mut self,
        values: &[NodeId],
        ports: &[NodeId],
        header: Option<NodeId>,
    ) -> Vec<(u32, u32)> {
        let mut named: Vec<(Symbol, (u32, u32))> = Vec::new();
        for &d in values {
            let tok = self.first_sig(d).and_then(|k| self.sym_of(k).map(|s| (k, s.1)));
            let (name, name_span) = match tok {
                Some((k, n)) => (n, self.token_bytes(k)),
                None => (NO_NAME, self.node_bytes(d)),
            };
            self.hir.defs.push(Def {
                name,
                name_span,
                params: Range::default(),
                body: ExprId(0),
                annotation: None,
                exposed: false,
                unsupported: None,
            });
            self.deps.push((Vec::new(), Vec::new()));
            named.push((name, name_span));
        }
        for &p in ports {
            let toks = self.own_tokens(p);
            let Some(&k) =
                toks.iter().find(|&&k| self.c.tree.tokens.kind[k as usize] == TokenKind::LowerName)
            else {
                continue;
            };
            let Some((_, name)) = self.sym_of(k) else { continue };
            let name_span = self.token_bytes(k);
            self.hir.other_values.push(nuni_ir::OtherValue {
                name,
                name_span,
                kind: nuni_ir::OtherValueKind::Port,
                annotation: None,
                exposed: false,
            });
            named.push((name, name_span));
        }
        let effects = self.manager_fields(header);
        for &(key, _) in &effects {
            let Some((_, name)) = self.sym_of(key) else { continue };
            let text = self.text(name);
            if text != "command" && text != "subscription" {
                continue;
            }
            let name_span = self.token_bytes(key);
            self.hir.other_values.push(nuni_ir::OtherValue {
                name,
                name_span,
                kind: nuni_ir::OtherValueKind::Effect,
                annotation: None,
                exposed: false,
            });
            named.push((name, name_span));
        }
        for (i, (name, at)) in named.into_iter().enumerate() {
            if name == NO_NAME {
                continue;
            }
            if let std::collections::hash_map::Entry::Vacant(e) = self.top.entry(name) {
                e.insert(ItemRef::new(ItemKind::Value, i as u32));
            } else {
                let msg =
                    format!("there are multiple top-level definitions of `{}`", self.text(name));
                self.names(codes::NAME_CLASH, at, msg);
            }
        }
        effects
    }

    /// An effect module's `where { key = Type, … }` fields, as (key token, type token).
    fn manager_fields(&self, header: Option<NodeId>) -> Vec<(u32, u32)> {
        let t = self.c.tree;
        let Some(h) = header else { return Vec::new() };
        let Some(m) =
            t.children(h).into_iter().find(|&c| t.node(c).kind == SyntaxKind::EffectManager)
        else {
            return Vec::new();
        };
        t.children(m)
            .into_iter()
            .filter(|&f| t.node(f).kind == SyntaxKind::ManagerField)
            .filter_map(|f| {
                let toks = self.own_tokens(f);
                let key = *toks.first()?;
                let ty = *toks
                    .iter()
                    .rev()
                    .find(|&&k| t.tokens.kind[k as usize] == TokenKind::UpperName)?;
                Some((key, ty))
            })
            .collect()
    }

    // ---- definitions and expressions ----

    /// Lowers the parameters and body of a definition or a lambda (`id`'s pattern children,
    /// then its one other child). A lambda's body is `delayed`: references in it do not count
    /// as direct uses for the cycle check. With a pattern beyond milestone 1's, the body is
    /// not walked: its names may be bound by that pattern (M3-D5).
    fn function(&mut self, id: NodeId, delayed: bool) -> (Range, ExprId) {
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
        let (params, complete) = self.binders(&pats);
        self.give(pats);
        self.lambda_depth += u32::from(delayed);
        let body = match body_node {
            Some(b) if complete => self.expr(b),
            Some(b) => {
                let at = self.node_bytes(b);
                self.error_expr(at)
            }
            None => {
                let at = self.node_bytes(id);
                self.error_expr(at)
            }
        };
        self.lambda_depth -= u32::from(delayed);
        self.exit_scope(mark);
        (self.hir.push_extra(params.into_iter().map(|p| p.0)), body)
    }

    /// Binds one pattern list (parameters of a definition or a lambda), checking duplicates
    /// within the list and shadowing of anything in scope. Also returns whether every pattern
    /// is one milestone 1 handles.
    fn binders(&mut self, pats: &[NodeId]) -> (Vec<PatId>, bool) {
        let t = self.c.tree;
        let mut bound_here: HashSet<Symbol> = HashSet::default();
        let mut out = Vec::new();
        let mut complete = true;
        for &p in pats {
            let at = self.node_bytes(p);
            let kind = match t.node(p).kind {
                SyntaxKind::PVar => {
                    let tok = self.first_sig(p).expect("PVar has a token");
                    let (_, name) = self.sym_of(tok).expect("PVar is a name");
                    if bound_here.contains(&name) {
                        let msg = format!(
                            "the name `{}` is used for more than one argument",
                            self.text(name)
                        );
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
                    bound_here.insert(name);
                    let local = self.hir.locals.push((name, at));
                    self.scope.push(name);
                    self.in_scope.entry(name).or_default().push(local);
                    PatKind::Var(local)
                }
                SyntaxKind::PAnything => PatKind::Anything,
                _ => {
                    complete = false;
                    self.unsupported_at(at);
                    PatKind::Error
                }
            };
            let id = self.hir.pats.push(kind);
            self.hir.pat_span.push(at);
            out.push(id);
        }
        (out, complete)
    }

    /// Leaves every scope entered since `mark`.
    fn exit_scope(&mut self, mark: usize) {
        for name in self.scope.drain(mark..) {
            if let Some(b) = self.in_scope.get_mut(&name) {
                b.pop();
            }
        }
    }

    fn push_expr(&mut self, kind: ExprKind, at: (u32, u32)) -> ExprId {
        self.hir.expr_span.push(at);
        self.hir.exprs.push(kind)
    }

    fn error_expr(&mut self, at: (u32, u32)) -> ExprId {
        self.push_expr(ExprKind::Error, at)
    }

    /// A variable or constructor reference (`Canonicalize/Expression.hs` `findVar`,
    /// `findVarQual`, `findCtor`).
    fn var(&mut self, tok: u32, at: (u32, u32)) -> ExprId {
        let t = self.c.tree;
        let kind = t.tokens.kind[tok as usize];
        let Some((qual, name)) = self.sym_of(tok) else { return self.error_expr(at) };
        let upper = matches!(kind, TokenKind::UpperName | TokenKind::QualUpper);
        if let Some(q) = qual
            && self.c.kernel
            && self.text(q).starts_with("Elm.Kernel.")
        {
            self.unsupported_at(at);
            return self.push_expr(ExprKind::Kernel(q, name), at);
        }
        if upper {
            let found = match qual {
                None => match self.top_ctors.get(&name) {
                    Some(&item) => Some(GlobalRef { module: self.c.module, item }),
                    None => {
                        let l = self.foreign.ctors.exposed(name);
                        self.report_lookup("constructor", None, name, at, l)
                    }
                },
                Some(q) => {
                    let l = self.foreign.ctors.qualified(q, name);
                    self.report_lookup("constructor", qual, name, at, l)
                }
            };
            // Constructors are beyond milestone 1's inference.
            self.unsupported_at(at);
            return match found {
                Some(g) => self.push_expr(ExprKind::Global(g), at),
                None => self.error_expr(at),
            };
        }
        if qual.is_none() {
            if let Some(&local) = self.in_scope.get(&name).and_then(|b| b.last()) {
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
        let l = match qual {
            None => self.foreign.values.exposed(name),
            Some(q) => self.foreign.values.qualified(q, name),
        };
        match self.report_lookup("variable", qual, name, at, l) {
            Some(g) => {
                // Another module's value: typed in milestone 4.
                self.unsupported_at(at);
                self.push_expr(ExprKind::Global(g), at)
            }
            None => self.error_expr(at),
        }
    }

    fn expr(&mut self, id: NodeId) -> ExprId {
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
            SyntaxKind::Missing | SyntaxKind::Error => self.error_expr(at),
            // Operators resolve now; the operands and the chain come in checkpoint 6.
            SyntaxKind::EBinOps => {
                for c in t.children(id) {
                    if t.node(c).kind == SyntaxKind::Operator {
                        self.binop(c);
                    }
                }
                self.unsupported_at(at);
                self.error_expr(at)
            }
            SyntaxKind::EOperatorRef => {
                self.binop(id);
                self.unsupported_at(at);
                self.error_expr(at)
            }
            // Checkpoint 6: not walked, so nothing in it is reported yet.
            _ => {
                self.unsupported_at(at);
                self.error_expr(at)
            }
        }
    }

    fn annotation(&mut self, a: NodeId) -> Option<AnnId> {
        let ty = ast::Annotation::cast(self.c.tree, a)?.tipe()?;
        Some(self.ty(ty))
    }

    fn push_ann(&mut self, kind: AnnKind, at: (u32, u32)) -> AnnId {
        self.hir.ann_span.push(at);
        self.hir.anns.push(kind)
    }
    // ---- ordering ----

    fn order(&mut self) {
        let n = self.hir.defs.len();
        let all: Vec<Vec<usize>> = (0..n)
            .map(|i| self.deps[DefIndex::from_usize(i)].0.iter().map(|d| d.index()).collect())
            .collect();
        let sccs = tarjan(n, &all);
        for scc in &sccs {
            let cyclic = scc.len() > 1 || all[scc[0]].contains(&scc[0]);
            if !cyclic {
                continue;
            }
            // Direct references from zero-parameter definitions, within the component.
            let local: HashMap<usize, usize> =
                scc.iter().enumerate().map(|(k, &d)| (d, k)).collect();
            let direct: Vec<Vec<usize>> = scc
                .iter()
                .map(|&d| {
                    let def = &self.hir.defs[DefIndex::from_usize(d)];
                    if def.params.len > 0 {
                        return Vec::new();
                    }
                    self.deps[DefIndex::from_usize(d)]
                        .1
                        .iter()
                        .filter_map(|x| local.get(&x.index()).copied())
                        .collect()
                })
                .collect();
            for sub in tarjan(scc.len(), &direct) {
                let bad = sub.len() > 1 || direct[sub[0]].contains(&sub[0]);
                if bad {
                    let first = DefIndex::from_usize(scc[*sub.iter().min().expect("non-empty")]);
                    let def = self.hir.defs[first];
                    let msg = format!(
                        "the `{}` value is defined directly in terms of itself, causing an infinite loop",
                        self.text(def.name)
                    );
                    self.names(codes::CYCLIC_VALUE, def.name_span, msg);
                }
            }
        }
        self.hir.set_sccs(sccs.into_iter().map(|s| s.into_iter().map(DefIndex::from_usize)));
    }
}

/// Tarjan's strongly connected components (Tarjan 1972), iterative so deep dependency chains
/// cannot overflow the stack. Components come out in reverse topological order: every
/// component appears after the components it depends on. Each component's members are in
/// ascending order.
pub fn tarjan(n: usize, edges: &[Vec<usize>]) -> Vec<Vec<usize>> {
    const UNSEEN: usize = usize::MAX;
    let mut index = vec![UNSEEN; n];
    let mut low = vec![0; n];
    let mut on_stack = vec![false; n];
    let mut stack = Vec::new();
    let mut out = Vec::new();
    let mut next = 0;
    for root in 0..n {
        if index[root] != UNSEEN {
            continue;
        }
        let mut call: Vec<(usize, usize)> = vec![(root, 0)];
        index[root] = next;
        low[root] = next;
        next += 1;
        stack.push(root);
        on_stack[root] = true;
        while let Some(&mut (v, ref mut i)) = call.last_mut() {
            if let Some(&w) = edges[v].get(*i) {
                *i += 1;
                if index[w] == UNSEEN {
                    index[w] = next;
                    low[w] = next;
                    next += 1;
                    stack.push(w);
                    on_stack[w] = true;
                    call.push((w, 0));
                } else if on_stack[w] {
                    low[v] = low[v].min(index[w]);
                }
            } else {
                call.pop();
                if let Some(&(parent, _)) = call.last() {
                    low[parent] = low[parent].min(low[v]);
                }
                if low[v] == index[v] {
                    let mut comp = Vec::new();
                    loop {
                        let w = stack.pop().expect("on stack");
                        on_stack[w] = false;
                        comp.push(w);
                        if w == v {
                            break;
                        }
                    }
                    comp.sort_unstable();
                    out.push(comp);
                }
            }
        }
    }
    out
}

/// An `exposing` entry with its byte range.
type Entry_ = (Entry, (u32, u32));

/// An entry of an `exposing` list.
#[derive(Clone, Copy)]
pub(crate) enum Entry {
    /// `name`.
    Lower(Symbol),
    /// `Name`, or `Name(..)` when open.
    Upper(Symbol, bool),
    /// `(op)`.
    Operator(Symbol),
}

/// Canonicalizes one module.
pub fn canonicalize(c: &ModuleInput<'_>) -> (Hir, Vec<Diagnostic>) {
    let mut l = Lower {
        c,
        hir: Hir { module: c.module, ..Hir::default() },
        diags: Vec::new(),
        foreign: Foreign::default(),
        top: HashMap::default(),
        top_types: HashMap::default(),
        top_ctors: HashMap::default(),
        scope: Vec::new(),
        in_scope: HashMap::default(),
        deps: IndexVec::new(),
        current: None,
        lambda_depth: 0,
        scratch: Vec::new(),
        name_at: std::cell::Cell::new(0),
        ops_ok: HashSet::default(),
    };
    l.module();
    (l.hir, l.diags)
}

#[cfg(test)]
mod tests {
    use super::tarjan;

    #[test]
    fn tarjan_orders_dependencies_first_and_finds_self_loops() {
        // 0 -> 1 -> 2 -> 1, 3 -> 3, 4 alone.
        let edges = vec![vec![1], vec![2], vec![1], vec![3], vec![]];
        let sccs = tarjan(5, &edges);
        let pos = |x: usize| sccs.iter().position(|c| c.contains(&x)).unwrap();
        assert!(pos(1) < pos(0), "dependencies come first: {sccs:?}");
        assert_eq!(sccs[pos(1)], vec![1, 2]);
        assert_eq!(sccs[pos(3)], vec![3]);
        assert_eq!(sccs.len(), 4);
    }

    #[test]
    fn tarjan_handles_long_chains_without_recursion() {
        let n = 200_000;
        let edges: Vec<Vec<usize>> =
            (0..n).map(|i| if i + 1 < n { vec![i + 1] } else { vec![] }).collect();
        let sccs = tarjan(n, &edges);
        assert_eq!(sccs.len(), n);
        assert_eq!(sccs[0], vec![n - 1]);
    }
}
