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

mod decls;
pub(crate) mod env;
mod expr;
mod literal;

use nuni_base::hash::FxHashMap as HashMap;

use nuni_base::{
    Diagnostic, FileId, Idx, IndexVec, Interner, ModuleId, Phase, Span, Symbol, codes,
};
use nuni_ir::{
    AnnId, AnnKind, Def, DefIndex, ExprId, GlobalRef, Hir, ItemKind, ItemRef, LocalId, Range,
};
use nuni_syntax::ast::{self, Syntax};
use nuni_syntax::{NodeId, SyntaxKind, TokenKind};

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
    /// The argument count of each of the module's constructors, by constructor index.
    own_ctor_arity: Vec<u32>,
    /// The `let`s being canonicalized, innermost last.
    let_frames: Vec<expr::LetFrame>,
    /// Each name a `let` binds: (its frame, its binding).
    let_node_of: HashMap<LocalId, (u32, u32)>,
    /// The byte ranges of top-level items the parser reported an error in, in order and
    /// disjoint (plan M5, recovery): no diagnostic comes from inside one.
    flagged: Vec<(u32, u32)>,
    /// The module's own types and constructors declared in such an item: a use of one is the
    /// poison node, with no diagnostic.
    poisoned: nuni_base::hash::FxHashSet<ItemRef>,
    /// Each `Char` (`true`) and `String` pattern literal's text, with its pool entry.
    literal_ids: HashMap<(bool, Vec<u8>), u32>,
    /// Whether such an item has no name the parser could read (an `exposing` entry may name
    /// it, so `EXPORT_NOT_FOUND` is not reported).
    nameless_flagged: bool,
}

/// What a later declaration of a name already declared at the top level does. A broken item
/// (one with a syntax error) never clashes, and a clean one takes a name whose first owner is
/// broken, so a recovered part adds no diagnostic (plan M5, recovery).
enum Claim {
    /// The first owner keeps the name, silently.
    Keep,
    /// The later declaration takes the name, silently.
    Take,
    /// A clash, reported at the later declaration.
    Clash,
}

impl Claim {
    fn of(later_broken: bool, first_broken: bool) -> Claim {
        if later_broken {
            Claim::Keep
        } else if first_broken {
            Claim::Take
        } else {
            Claim::Clash
        }
    }
}

impl<'a> Lower<'a> {
    fn span(&self, (s, e): (u32, u32)) -> Span {
        Span::new(self.c.file, s, e)
    }

    /// Whether `at` lies in a top-level item the parser reported an error in.
    fn in_flagged(&self, at: (u32, u32)) -> bool {
        inside(&self.flagged, at)
    }

    fn names(&mut self, code: nuni_base::DiagCode, at: (u32, u32), msg: String) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Names, code, span, msg));
    }

    /// The byte range of a node, from its first to its last significant token (trivia
    /// excluded).
    fn node_bytes(&self, id: NodeId) -> (u32, u32) {
        // Tight scans: this runs for every expression, pattern and type (S5 chains).
        let t = self.c.tree;
        let n = t.node(id);
        let kinds = &t.tokens.kind;
        let skip = |k: TokenKind| k.is_trivia() || k == TokenKind::DocComment;
        let mut first = n.first_token;
        while first < n.end_token && skip(kinds[first as usize]) {
            first += 1;
        }
        if first == n.end_token {
            let at = t.tokens.start[n.first_token as usize];
            return (at, at);
        }
        let mut last = n.end_token - 1;
        while kinds[last as usize].is_trivia() {
            last -= 1;
        }
        (t.tokens.start[first as usize], t.tokens.start[last as usize + 1])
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
        let mut out: Vec<u32> = self.own_tokens_rev(id).collect();
        out.reverse();
        out
    }

    /// [`Lower::own_tokens`] last first, without allocating.
    fn own_tokens_rev(&self, id: NodeId) -> impl Iterator<Item = u32> + use<'_> {
        let t = self.c.tree;
        let n = t.node(id);
        let mut kids = Syntax::new(t, id).children_rev().peekable();
        let mut tok = n.end_token;
        std::iter::from_fn(move || {
            while tok > n.first_token {
                let prev = tok - 1;
                if let Some(&c) = kids.peek() {
                    let cn = t.node(c);
                    // Children are ordered and inside the node; an empty one covers nothing.
                    if cn.first_token >= cn.end_token {
                        kids.next();
                        continue;
                    }
                    if prev < cn.end_token {
                        tok = cn.first_token;
                        kids.next();
                        continue;
                    }
                }
                tok = prev;
                let k = t.tokens.kind[prev as usize];
                if !k.is_trivia() && k != TokenKind::DocComment {
                    return Some(prev);
                }
            }
            None
        })
    }

    /// The first of `id`'s own tokens of `kind`.
    fn own_token(&self, id: NodeId, kind: TokenKind) -> Option<u32> {
        let kinds = &self.c.tree.tokens.kind;
        self.own_tokens_rev(id).filter(|&k| kinds[k as usize] == kind).last()
    }

    /// A record type's or pattern's extension variable token (`{ r | … }`), if it has one.
    fn record_ext(&self, id: NodeId) -> Option<u32> {
        self.own_token(id, TokenKind::Bar)?;
        self.own_token(id, TokenKind::LowerName)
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
        // An operator's run is named on its first character: one lookup in the common case.
        let t = self.c.tree;
        let n = t.node(id);
        let first =
            (n.first_token..n.end_token).find(|&k| !t.tokens.kind[k as usize].is_trivia())?;
        if let Some((_, s)) = self.sym_of(first) {
            return Some(s);
        }
        (first + 1..n.end_token).find_map(|k| self.sym_of(k)).map(|s| s.1)
    }

    /// `Q.name` or `name`, for messages.
    fn qualified_text(&self, q: Option<Symbol>, name: Symbol) -> String {
        match q {
            Some(q) => format!("{}.{}", self.text(q), self.text(name)),
            None => self.text(name).to_owned(),
        }
    }

    /// The first child of a node, without allocating.
    fn first_child(&self, id: NodeId) -> Option<NodeId> {
        Syntax::new(self.c.tree, id).children_rev().last()
    }

    /// The children of a node in a scratch list; return it with [`Lower::give`].
    fn kids(&mut self, id: NodeId) -> Vec<NodeId> {
        let mut v = self.take();
        Syntax::new(self.c.tree, id).children_into(&mut v);
        v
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
        self.flagged =
            items.iter().filter(|&&c| t.node(c).errored()).map(|&c| self.node_bytes(c)).collect();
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
        self.foreign.finish();
        self.declare_types(&unions, &aliases);
        let effects = self.declare_values(&values, &ports, header);
        self.define_types(&unions, &aliases);
        self.infixes(&infixes);

        for (idx, &d) in values.iter().enumerate() {
            let idx = DefIndex::from_usize(idx);
            if t.node(d).errored() {
                // Bound, with the poison body and no annotation: its uses add nothing (I6).
                let at = self.node_bytes(d);
                self.hir.defs[idx].body = self.push_expr(nuni_ir::ExprKind::Error, at);
                continue;
            }
            self.current = Some(idx);
            // An annotation is the definition's own child (`chompMatchingName` in the parser).
            let ann = ast::ValueDecl::cast(t, d).and_then(|v| v.annotation());
            let annotation = ann.and_then(|a| self.annotation(a.syntax().id()));
            let (params, body) = self.function(d, false);
            let (name, name_span) = (self.hir.defs[idx].name, self.hir.defs[idx].name_span);
            self.check_annotation(annotation, params.len as usize, name, name_span);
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

    /// The imports, in the driver's order: the default imports, then the written ones. A
    /// kernel import has no interface and brings nothing (`Foreign.hs` `toSafeImports`).
    fn imports(&mut self, written: &[NodeId]) {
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
            for (k, p) in self.foreign.import(imp.module, iface, prefix, spec.open, &exposing) {
                self.import_problem(p, exposing[k], (0, 0), spec.module);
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
            let list: Vec<env::Exposed> = entries.iter().map(|&(e, _)| e).collect();
            let problems = self.foreign.import(imp.module, iface, prefix, open, &list);
            let module = self.text(iface.canonical.module).to_owned();
            for (k, p) in problems {
                self.import_problem(p, entries[k].0, entries[k].1, &module);
            }
        }
    }

    fn import_problem(
        &mut self,
        p: env::ImportProblem,
        entry: env::Exposed,
        at: (u32, u32),
        module: &str,
    ) {
        let (code, msg) = match p {
            env::ImportProblem::NotFound => {
                let name = match entry {
                    env::Exposed::Lower(n) | env::Exposed::Upper { name: n, .. } => {
                        format!("`{}`", self.text(n))
                    }
                    env::Exposed::Operator(op) => format!("`({})`", self.text(op)),
                };
                let msg = format!("the `{module}` module does not expose {name}");
                (codes::IMPORT_EXPOSING_NOT_FOUND, msg)
            }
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
    fn exposing_entries(&self, e: NodeId) -> (bool, Vec<ExposedAt>) {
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
                        if upper {
                            env::Exposed::Upper { name, open }
                        } else {
                            env::Exposed::Lower(name)
                        },
                        span,
                    ));
                }
                SyntaxKind::ExposedOperator => {
                    // `(..)` names no operator: it is never exposed.
                    out.push((env::Exposed::Operator(self.op_symbol(c).unwrap_or(NO_NAME)), at));
                }
                _ => {}
            }
        }
        (open, out)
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
            let tok = ast::ValueDecl::cast(self.c.tree, d)
                .and_then(|v| v.name_token())
                .or_else(|| self.first_sig(d))
                .and_then(|k| self.sym_of(k).map(|s| (k, s.1)));
            let (name, name_span) = match tok {
                Some((k, n)) => (n, self.token_bytes(k)),
                None => (NO_NAME, self.node_bytes(d)),
            };
            self.nameless_flagged |= name == NO_NAME && self.c.tree.node(d).errored();
            self.hir.defs.push(Def {
                name,
                name_span,
                params: Range::default(),
                body: ExprId(0),
                annotation: None,
                exposed: false,
            });
            self.deps.push((Vec::new(), Vec::new()));
            named.push((name, name_span));
        }
        for &p in ports {
            let Some(k) = self.own_token(p, TokenKind::LowerName) else { continue };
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
            let item = ItemRef::new(ItemKind::Value, i as u32);
            let Some(&first) = self.top.get(&name) else {
                self.top.insert(name, item);
                continue;
            };
            let first_broken = first.kind() == ItemKind::Value
                && (first.index() as usize) < self.hir.defs.len()
                && self.in_flagged(self.hir.defs[DefIndex(first.index())].name_span);
            match Claim::of(self.in_flagged(at), first_broken) {
                Claim::Keep => {}
                Claim::Take => {
                    self.top.insert(name, item);
                }
                Claim::Clash => {
                    let msg = format!(
                        "there are multiple top-level definitions of `{}`",
                        self.text(name)
                    );
                    self.names(codes::NAME_CLASH, at, msg);
                }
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
        let cyclic: Vec<bool> =
            sccs.iter().map(|scc| scc.len() > 1 || all[scc[0]].contains(&scc[0])).collect();
        for (scc, _) in sccs.iter().zip(&cyclic).filter(|(_, c)| **c) {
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
        self.hir.set_sccs(
            sccs.into_iter().zip(cyclic).map(|(s, c)| (s.into_iter().map(DefIndex::from_usize), c)),
        );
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

/// What [`canonicalize`] reads.
pub struct ModuleInput<'a> {
    /// The module's session ID.
    pub module: ModuleId,
    /// Its file, for spans.
    pub file: FileId,
    /// The source bytes the tree spans.
    pub source: &'a [u8],
    /// The parsed tree, with name symbols remapped to session IDs.
    pub tree: &'a nuni_syntax::SyntaxTree,
    /// The session interner (read-only).
    pub interner: &'a Interner,
    /// The module's canonical name (an application's package is `author/project`, as Elm's).
    pub canonical: nuni_ir::ModuleName,
    /// Whether its package is a kernel package (it may refer to `Elm.Kernel.*`).
    pub kernel: bool,
    /// The default imports it gets ([`default_imports`], or none without elm/core).
    pub defaults: &'a [ImportSpec],
    /// Its imports, resolved: one per default import, then one per written `import`. A
    /// shorter list (a module whose imports were not resolved) leaves the rest out.
    pub imports: &'a [nuni_ir::Import<'a>],
}

/// An import Elm adds to every module outside elm/core (`Elm/Compiler/Imports.hs`), before
/// the module's own imports.
#[derive(Clone, Copy, Debug)]
pub struct ImportSpec {
    /// The imported module.
    pub module: &'static str,
    /// Its alias.
    pub alias: Option<&'static str>,
    /// `exposing (..)`.
    pub open: bool,
    /// Exposed types, each with whether its constructors come too (`Maybe(..)`).
    pub types: &'static [(&'static str, bool)],
    /// Exposed operators.
    pub operators: &'static [&'static str],
}

const fn spec(
    module: &'static str,
    alias: Option<&'static str>,
    types: &'static [(&'static str, bool)],
) -> ImportSpec {
    ImportSpec { module, alias, open: false, types, operators: &[] }
}

const DEFAULT_IMPORTS: [ImportSpec; 11] = [
    ImportSpec { open: true, ..spec("Basics", None, &[]) },
    spec("Debug", None, &[]),
    ImportSpec { operators: &["::"], ..spec("List", None, &[]) },
    spec("Maybe", None, &[("Maybe", true)]),
    spec("Result", None, &[("Result", true)]),
    spec("String", None, &[("String", false)]),
    spec("Char", None, &[("Char", false)]),
    spec("Tuple", None, &[]),
    spec("Platform", None, &[("Program", false)]),
    spec("Platform.Cmd", Some("Cmd"), &[("Cmd", false)]),
    spec("Platform.Sub", Some("Sub"), &[("Sub", false)]),
];

/// The imports every module of `package` gets implicitly: none in elm/core
/// (`Parse/Module.hs:80`), Elm's eleven defaults elsewhere. The driver builds the import graph
/// from them and canonicalization resolves names with them, so the two agree.
pub fn default_imports(package: &str) -> &'static [ImportSpec] {
    if package == "elm/core" { &[] } else { &DEFAULT_IMPORTS }
}

/// An entry of an `exposing` list with its byte range.
type ExposedAt = (env::Exposed, (u32, u32));

/// Canonicalizes one module.
pub fn canonicalize(c: &ModuleInput<'_>) -> (Hir, Vec<Diagnostic>) {
    let mut l = Lower {
        c,
        hir: Hir { module: c.module, ..Hir::default() },
        diags: Vec::new(),
        foreign: Foreign::new(),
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
        own_ctor_arity: Vec::new(),
        let_frames: Vec::new(),
        let_node_of: HashMap::default(),
        flagged: Vec::new(),
        poisoned: Default::default(),
        literal_ids: HashMap::default(),
        nameless_flagged: false,
    };
    l.module();
    let Lower { hir, mut diags, flagged, .. } = l;
    diags.retain(|d| !inside(&flagged, (d.primary.start, d.primary.end)));
    (hir, diags)
}

/// Whether `at` lies inside one of the sorted, disjoint `ranges`.
fn inside(ranges: &[(u32, u32)], at: (u32, u32)) -> bool {
    let i = ranges.partition_point(|&(s, _)| s <= at.0);
    i > 0 && at.1 <= ranges[i - 1].1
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
