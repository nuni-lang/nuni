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
//! - classes: unknown or ambiguous classes; a constraint on anything but a variable its
//!   context may constrain; a method whose type misses its class's variable or whose context
//!   constrains it; a method exposed or imported without its class;
//! - instances: a head other than a type constructor applied to distinct variables, a method
//!   not of the class, defined twice or missing without a default, an orphan, a second
//!   instance of one class and type constructor;
//! - values: a parameter or lambda binder may not shadow a local or a top-level name
//!   (`Environment.hs:140`, `addLocalBoth`), nor repeat within one pattern list; unknown or
//!   ambiguous names;
//! - `exposing` may list only defined names, each once (`Module.hs:225-277`).
//!
//! Definition order (`Canonicalize/Module.hs:70-117,187-202`): strongly connected components
//! over *all* references give the inference order (Tarjan, dependencies first). Each cyclic
//! component is split again using only *direct* references, those not under a lambda, and
//! only from zero-parameter definitions; a cycle there would never terminate (CYCLIC VALUE).

mod classes;
mod decls;
pub(crate) mod env;
mod expr;
mod instances;
mod literal;
mod messages;

use nuni_base::graph;
use nuni_base::similar::{did_you_mean, similar};
use nuni_base::hash::FxHashMap as HashMap;

use nuni_base::{
    ByteRange, Diagnostic, FileId, Idx, IndexVec, Interner, ModuleId, Phase, Span, Symbol, codes,
};
use nuni_ir::{
    AnnId, AnnKind, Def, DefIndex, ExprId, ExprKind, GlobalRef, Hir, ItemKind, ItemRef, LocalId,
    Owner, Range, WrittenContext, inside,
};
use nuni_syntax::ast::{self, Decl};
use nuni_syntax::{NodeId, TokenKind};

use env::{Foreign, Lookup};

pub(crate) use nuni_ir::NO_NAME;

/// After so many problems, an unknown name is reported without names like it.
const SUGGESTED: usize = 100;

/// What an effect manager's field declares: its commands or its subscriptions.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Command,
    Subscription,
}

/// One `key = Type` field of an effect module's `where`.
struct EffectField {
    key: u32,
    ty: u32,
    /// The key's name and meaning when it is `command` or `subscription` (only those are
    /// values); any other key is still a field, for the diagnostics' position.
    effect: Option<(Symbol, Effect)>,
}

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
    /// Its own classes: `ItemRef(Class, i)`.
    top_classes: HashMap<Symbol, ItemRef>,
    /// The definitions reached through a class, default methods and instances' methods, each
    /// with its `ValueDecl` node, their bodies to lower after the module's own.
    members: Vec<(DefIndex, NodeId)>,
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
    /// A scratch list of an operator's characters ([`Lower::op_symbol`]'s input).
    op_chars: std::cell::Cell<Vec<u32>>,
    /// Where the last name lookup landed in `NameSyms` (`get_near`'s cursor).
    name_at: std::cell::Cell<usize>,
    /// The argument count of each of the module's constructors, by constructor index.
    own_ctor_arity: Vec<u32>,
    /// The `let`s being canonicalized, innermost last.
    let_frames: Vec<expr::LetFrame>,
    /// Each name a `let` binds: (its frame, its binding).
    let_node_of: HashMap<LocalId, (u32, u32)>,
    /// The module's own values, types and constructors declared in such an item. A use of a
    /// type or constructor is then the poison node, with no diagnostic ([`Lower::find_named`]);
    /// values are here only so [`Lower::declare`] lets a clean later namesake take the name (a
    /// broken value's body is the poison node instead).
    poisoned: nuni_base::hash::FxHashSet<ItemRef>,
    /// Each `Char` (`true`) and `String` pattern literal's text, with its pool entry.
    literal_ids: HashMap<(bool, Vec<u8>), u32>,
    /// The `ES.String` text of the expression literal being decoded, reused so that an
    /// expression literal allocates nothing of its own.
    es_text: Vec<u8>,
    /// Whether such an item has no name the parser could read (an `exposing` entry may name
    /// it, so `EXPORT_NOT_FOUND` is not reported).
    nameless_flagged: bool,
}

impl<'a> Lower<'a> {
    fn span(&self, at: ByteRange) -> Span {
        at.in_file(self.c.file)
    }

    /// Declares `item`, named `name` at `at`, among the module's own names (`table` picks
    /// `top`, `top_types` or `top_ctors`): whether it clashes with an earlier owner. An item
    /// inside one the parser reported an error in is poisoned (a nameless one noted); it never
    /// clashes and keeps no name another owns, and a clean item takes a name whose first owner
    /// is poisoned, so a recovered part adds no diagnostic (plan M5, recovery).
    fn declare(
        &mut self,
        table: fn(&mut Self) -> &mut HashMap<Symbol, ItemRef>,
        item: ItemRef,
        name: Symbol,
        at: ByteRange,
    ) -> bool {
        let broken = inside(&self.hir.flagged, at);
        if broken {
            self.poisoned.insert(item);
            self.nameless_flagged |= name == NO_NAME;
        }
        if name == NO_NAME {
            return false;
        }
        let first = *table(self).entry(name).or_insert(item);
        if first == item || broken {
            return false;
        }
        if self.poisoned.contains(&first) {
            table(self).insert(name, item);
            return false;
        }
        true
    }

    fn names(&mut self, code: nuni_base::DiagCode, at: ByteRange, msg: impl Into<String>) {
        let span = self.span(at);
        self.diags.push(Diagnostic::error(Phase::Names, code, span, msg.into()));
    }

    /// The `Limit` of a type builder that cut annotation `a` at the depth (one per builder).
    fn depth_limit(&mut self, a: AnnId) {
        let span = self.span(self.hir.ann_span[a]);
        let msg = nuni_base::TYPE_DEPTH_MESSAGE;
        self.diags.push(Diagnostic::limit(Phase::Names, codes::TYPE_DEPTH_LIMIT, span, msg));
    }

    /// A type builder for this module's annotations.
    fn builder(&self) -> nuni_ir::builder::TypeBuilder<'_> {
        nuni_ir::builder::TypeBuilder::new(
            &self.hir,
            &self.foreign.interfaces,
            self.c.module,
            self.c.canonical,
        )
    }

    fn token_bytes(&self, tok: u32) -> ByteRange {
        let (start, end) = self.c.tree.tokens.range(tok);
        ByteRange::new(start, end)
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
        // The one name that the lexer gives no symbol and yet stands as an operator.
        if s == NO_NAME { ".." } else { self.c.interner.resolve(s) }
    }

    /// The symbol of an operator from its characters (`fill` lists them, into a reused
    /// buffer), if the lexer named it: the run is named on its first character, so one lookup
    /// in the common case.
    fn op_symbol(&self, fill: impl FnOnce(&mut Vec<u32>)) -> Option<Symbol> {
        let mut chars = self.op_chars.take();
        fill(&mut chars);
        let symbol = chars.iter().find_map(|&k| self.sym_of(k)).map(|s| s.1);
        self.op_chars.set(chars);
        symbol
    }

    /// `Q.name` or `name`, for messages.
    fn qualified_text(&self, q: Option<Symbol>, name: Symbol) -> String {
        messages::qualified(q.map(|q| self.text(q)), self.text(name))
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

    /// The nodes `fill` lists, each lowered by `lower`, in order (through a scratch list).
    fn lowered<T>(
        &mut self,
        fill: impl FnOnce(&mut Vec<NodeId>),
        mut lower: impl FnMut(&mut Self, NodeId) -> T,
    ) -> Vec<T> {
        let mut nodes = self.take();
        fill(&mut nodes);
        let out = nodes.iter().map(|&c| lower(self, c)).collect();
        self.give(nodes);
        out
    }

    /// A port's name and its span, when the parser read one (only those are values).
    fn port_name(&self, p: ast::PortDecl<'_>) -> Option<(Symbol, ByteRange)> {
        let k = p.name()?;
        Some((self.sym_of(k)?.1, self.token_bytes(k)))
    }

    /// A type or constructor by name (`Env.findType`, `findCtor` and their qualified forms):
    /// the module's own (`own` picks `top_types` or `top_ctors`) first, where a poisoned one is
    /// the poison node (`None`, no diagnostic), else the imports' in namespace `ns`.
    fn find_named(
        &mut self,
        own: fn(&Self) -> &HashMap<Symbol, ItemRef>,
        ns: env::Ns,
        subject: messages::Subject,
        qual: Option<Symbol>,
        name: Symbol,
        at: ByteRange,
    ) -> Option<GlobalRef> {
        let found = match qual {
            None => match own(self).get(&name) {
                Some(&item) if self.poisoned.contains(&item) => return None,
                Some(&item) => return Some(GlobalRef { module: self.c.module, item }),
                None => self.foreign.exposed(ns, name),
            },
            Some(q) => self.foreign.qualified(ns, q, name),
        };
        self.report_lookup(subject, qual, name, at, found)
    }

    fn report_lookup(
        &mut self,
        subject: messages::Subject,
        q: Option<Symbol>,
        name: Symbol,
        at: ByteRange,
        l: Lookup,
    ) -> Option<GlobalRef> {
        match l {
            Lookup::Found(g) => Some(g),
            Lookup::Ambiguous(gs) => {
                let homes: Vec<String> = gs
                    .iter()
                    .map(|g| match self.c.imports.iter().find(|i| i.module == g.module) {
                        Some(nuni_ir::Import { name: Some(name), .. }) => {
                            self.text(*name).to_owned()
                        }
                        _ => "List".to_owned(),
                    })
                    .collect();
                let msg = messages::ambiguous(subject, &self.qualified_text(q, name), &homes);
                self.names(codes::AMBIGUOUS_NAME, at, msg);
                None
            }
            Lookup::Missing => {
                let msg = messages::not_found(subject, &self.qualified_text(q, name));
                let d = Diagnostic::error(Phase::Names, subject.missing_code(), self.span(at), msg);
                let d = self.suggest(d, subject, q, name);
                self.diags.push(d);
                None
            }
        }
    }

    /// Adds the names in scope that may have been meant to `d`, a name not found.
    fn suggest(
        &self,
        d: Diagnostic,
        subject: messages::Subject,
        q: Option<Symbol>,
        name: Symbol,
    ) -> Diagnostic {
        // A module of nothing but unknown names is no slip.
        if self.diags.len() > SUGGESTED {
            return d;
        }
        let (ns, own) = match subject {
            messages::Subject::Variable => (env::Ns::Values, &self.top),
            messages::Subject::Constructor => (env::Ns::Ctors, &self.top_ctors),
            messages::Subject::Type => (env::Ns::Types, &self.top_types),
            messages::Subject::Class => (env::Ns::Classes, &self.top_classes),
        };
        let at = d.primary;
        let above = format!("{}:", d.message);
        let text = |s: Symbol| self.text(s);
        let (names, first) = match q {
            None => {
                let homes = self.foreign.prefixes_of(ns, name);
                if homes.is_empty() {
                    let locals = self.in_scope.iter().filter(|(_, b)| !b.is_empty()).map(|b| *b.0);
                    let locals = locals.filter(|_| ns == env::Ns::Values);
                    let known = locals.chain(own.keys().copied()).chain(self.foreign.all_exposed(ns));
                    let mut near: Vec<String> =
                        similar(text(name), known.map(text)).into_iter().map(String::from).collect();
                    if near.is_empty() {
                        // A slip in a name that also lacks its module.
                        let known = self.foreign.prefixes().filter_map(|p| {
                            Some((p, self.foreign.all_qualified(ns, p)?))
                        });
                        let known: Vec<(Symbol, Vec<Symbol>)> = known.collect();
                        let names = known.iter().flat_map(|(_, names)| names.iter().map(|&n| text(n)));
                        for close in similar(text(name), names) {
                            let has = known.iter().filter(|(_, ns)| ns.iter().any(|&n| text(n) == close));
                            near.extend(has.map(|&(p, _)| messages::qualified(Some(text(p)), close)));
                        }
                        near.truncate(4);
                    }
                    (near, None)
                } else {
                    let named = |m: &Symbol| self.qualified_text(Some(*m), name);
                    (homes.iter().take(4).map(named).collect(), None)
                }
            }
            Some(q) => match self.foreign.all_qualified(ns, q) {
                Some(known) => {
                    let near = similar(text(name), known.into_iter().map(text));
                    (near.into_iter().map(|n| messages::qualified(Some(text(q)), n)).collect(), None)
                }
                None => {
                    let near = similar(text(q), self.foreign.prefixes().map(text));
                    let has = |m: &&str| {
                        let under = self.foreign.prefixes_of(ns, name);
                        under.iter().any(|&u| text(u) == *m)
                    };
                    let near: Vec<String> = near
                        .into_iter()
                        .filter(has)
                        .map(|m| messages::qualified(Some(m), text(name)))
                        .collect();
                    (near, Some(messages::no_such_prefix(text(q))))
                }
            },
        };
        let hint = did_you_mean(&names).or_else(|| {
            if ns == env::Ns::Types && q.is_none() {
                return messages::type_missing(text(name));
            }
            first.is_some().then(|| messages::import_missing(q.map_or("", text)))
        });
        let below: Vec<String> =
            first.into_iter().chain(hint.map(|h| format!("Hint: {h}"))).collect();
        d.explain(above, below.join("\n\n")).offer(at, &names)
    }

    // ---- top level ----

    fn module(&mut self) {
        let t = self.c.tree;
        let mut header = None;
        let (mut imports, mut values, mut aliases, mut unions, mut ports, mut infixes) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let (mut classes, mut instances) = (Vec::new(), Vec::new());
        let mut items = Vec::new();
        ast::Module::of(t).decls_into(&mut items);
        self.hir.flagged = items
            .iter()
            .map(|d| d.syntax().id())
            .filter(|&c| t.node(c).errored())
            .map(|c| t.extent(c))
            .collect();
        for item in items {
            match item {
                Decl::Header(h) => header = Some(h),
                Decl::Import(i) => imports.push(i),
                Decl::Value(v) => values.push(v),
                Decl::Alias(a) => aliases.push(a),
                Decl::Union(u) => unions.push(u),
                Decl::Port(p) => ports.push(p),
                Decl::Infix(i) => infixes.push(i),
                Decl::Class(c) => classes.push(c),
                Decl::Instance(i) => instances.push(i),
                Decl::Hole(_) => {}
            }
        }
        self.imports(&imports);
        self.foreign.finish();
        self.declare_types(&unions, &aliases);
        self.declare_classes(&classes);
        self.declare_values(&values);
        self.declare_methods(&classes);
        self.define_types(&unions, &aliases);
        self.define_classes(&classes);
        self.deriving(&unions);
        self.instances(&instances);
        // After every definition, the classes' and the instances' among them: their indices
        // follow the definitions'.
        let effects = self.declare_others(&ports, header);
        self.infixes(&infixes);

        for (idx, &v) in values.iter().enumerate() {
            let idx = DefIndex::from_usize(idx);
            let d = v.syntax().id();
            if self.poisoned_body(idx, d) {
                continue;
            }
            // An annotation is the definition's own child (`chompMatchingName` in the parser).
            let annotation = v.annotation().and_then(|a| self.annotation(a));
            self.body(idx, d, annotation);
        }
        for (idx, d) in std::mem::take(&mut self.members) {
            if !self.poisoned_body(idx, d) {
                let annotation = self.hir.defs[idx].annotation;
                self.body(idx, d, annotation);
            }
        }
        self.current = None;

        self.ports(&ports);
        self.effects(effects);
        self.exports(header);
        self.order();
    }

    /// The imports, in the driver's order: the default imports, then the written ones. A
    /// kernel import has no interface and brings nothing (`Foreign.hs` `toSafeImports`).
    fn imports(&mut self, written: &[ast::Import<'_>]) {
        let mut given = self.c.imports.iter();
        for spec in self.c.defaults {
            let Some(imp) = given.next() else { return };
            let Some(iface) = imp.interface else { continue };
            let get = |s: &str| self.c.interner.get(s);
            let prefix = match spec.alias {
                Some(a) => get(a),
                None => imp.name,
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
                self.import_problem(p, exposing[k], ByteRange::default(), spec.module);
            }
        }
        for &node in written {
            let Some(imp) = given.next() else { return };
            let Some(iface) = imp.interface else { continue };
            let alias = node.alias().and_then(|a| a.name()).and_then(|k| self.sym_of(k));
            let prefix = alias.map(|(_, s)| s).or(imp.name);
            let (open, entries) = match node.exposing() {
                None => (false, Vec::new()),
                Some(e) => self.exposing_entries(e),
            };
            let list: Vec<env::Exposed> = entries.iter().map(|&(e, _)| e).collect();
            let problems = self.foreign.import(imp.module, iface, prefix, open, &list);
            let module = self.text(imp.name.unwrap_or(iface.canonical.module)).to_owned();
            for (k, p) in problems {
                self.import_problem(p, entries[k].0, entries[k].1, &module);
            }
        }
    }

    fn import_problem(
        &mut self,
        p: env::ImportProblem,
        entry: env::Exposed,
        at: ByteRange,
        module: &str,
    ) {
        let (code, msg) = match p {
            env::ImportProblem::NotFound => {
                let msg = match entry {
                    env::Exposed::Lower(n) | env::Exposed::Upper { name: n, .. } => {
                        messages::not_exposed(module, self.text(n), false)
                    }
                    env::Exposed::Operator(op) => {
                        messages::not_exposed(module, self.text(op), true)
                    }
                };
                (codes::IMPORT_EXPOSING_NOT_FOUND, msg)
            }
            env::ImportProblem::CtorByName(union) => {
                (codes::IMPORT_CTOR_BY_NAME, messages::ctor_by_name(self.text(union)))
            }
            env::ImportProblem::OpenAlias => {
                (codes::IMPORT_OPEN_ALIAS, messages::IMPORT_OPEN_ALIAS.to_owned())
            }
            env::ImportProblem::MethodByName(class) => {
                (codes::METHOD_BY_NAME, messages::method_by_name(self.text(class), true))
            }
            env::ImportProblem::ClosedClass(name) => {
                (codes::IMPORT_CLOSED_CLASS, messages::closed_class(self.text(name)))
            }
        };
        self.names(code, at, msg);
    }

    /// An `exposing` list: whether it is `(..)`, and each entry with its byte range.
    fn exposing_entries(&self, e: ast::Exposing<'_>) -> (bool, Vec<ExposedAt>) {
        let t = self.c.tree;
        let mut items = Vec::new();
        e.items_into(&mut items);
        let mut out = Vec::new();
        for c in items {
            let at = t.extent(c);
            if let Some(n) = ast::ExposedName::cast(t, c) {
                let Some((k, (_, name))) = n.name().and_then(|k| Some((k, self.sym_of(k)?))) else {
                    continue;
                };
                let upper = matches!(t.token_kind(k), TokenKind::UpperName | TokenKind::QualUpper);
                let open = n.all().is_some();
                let span = if open { at } else { self.token_bytes(k) };
                let entry = if upper {
                    env::Exposed::Upper { name, open }
                } else {
                    env::Exposed::Lower(name)
                };
                out.push((entry, span));
            } else if let Some(o) = ast::ExposedOperator::cast(t, c) {
                // `(..)` names no operator: it is never exposed.
                let symbol = self.op_symbol(|v| o.ops_into(v)).unwrap_or(NO_NAME);
                out.push((env::Exposed::Operator(symbol), at));
            }
        }
        (e.exposes_all(), out)
    }

    // ---- values ----

    /// Registers the top-level definitions; a name defined twice is a clash.
    fn declare_values(&mut self, values: &[ast::ValueDecl<'_>]) {
        for &d in values {
            let (name, name_span) = self.name_at(d.name_token(), d.syntax().id());
            let idx = self.push_def(name, name_span, Owner::Module);
            self.declare_value(ItemRef::new(ItemKind::Value, idx.0), name, name_span);
        }
    }

    /// Registers the ports, then an effect manager's `command`/`subscription` (`Local.hs`
    /// `collectVars`), after every definition. Returns the effect manager's fields.
    fn declare_others(
        &mut self,
        ports: &[ast::PortDecl<'_>],
        header: Option<ast::ModuleHeader<'_>>,
    ) -> Vec<EffectField> {
        let mut named: Vec<(Symbol, ByteRange)> = Vec::new();
        for &p in ports {
            let Some((name, name_span)) = self.port_name(p) else { continue };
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
        for f in &effects {
            let Some((name, _)) = f.effect else { continue };
            let name_span = self.token_bytes(f.key);
            self.hir.other_values.push(nuni_ir::OtherValue {
                name,
                name_span,
                kind: nuni_ir::OtherValueKind::Effect,
                annotation: None,
                exposed: false,
            });
            named.push((name, name_span));
        }
        let defs = self.hir.defs.len();
        for (i, &(name, at)) in named.iter().enumerate() {
            self.declare_value(ItemRef::new(ItemKind::Value, (defs + i) as u32), name, at);
        }
        effects
    }

    /// The name token `tok` names, with its byte range; without one, the nameless name at
    /// node `d`.
    fn name_at(&self, tok: Option<u32>, d: NodeId) -> (Symbol, ByteRange) {
        match tok.and_then(|k| self.sym_of(k).map(|s| (k, s.1))) {
            Some((k, n)) => (n, self.token_bytes(k)),
            None => (NO_NAME, self.c.tree.extent(d)),
        }
    }

    /// Declares `item`, a value or a method, among the module's values: a name defined twice
    /// is a clash (`names.decl.clash`).
    fn declare_value(&mut self, item: ItemRef, name: Symbol, at: ByteRange) {
        if self.declare(|l| &mut l.top, item, name, at) {
            let msg = messages::duplicate_value(self.text(name));
            self.names(codes::NAME_CLASH, at, msg);
        }
    }

    /// An effect module's `where { key = Type, … }` fields, in written order.
    fn manager_fields(&self, header: Option<ast::ModuleHeader<'_>>) -> Vec<EffectField> {
        let t = self.c.tree;
        let Some(m) = header.and_then(|h| h.manager()) else { return Vec::new() };
        let mut fields = Vec::new();
        m.fields_into(&mut fields);
        let field = |f| {
            let f = ast::ManagerField::cast(t, f)?;
            let (key, ty) = (f.name()?, f.tipe()?);
            let effect = self.sym_of(key).and_then(|(_, name)| match self.text(name) {
                "command" => Some((name, Effect::Command)),
                "subscription" => Some((name, Effect::Subscription)),
                _ => None,
            });
            Some(EffectField { key, ty, effect })
        };
        fields.into_iter().filter_map(field).collect()
    }

    /// Adds a top-level definition, its body to come.
    fn push_def(&mut self, name: Symbol, name_span: ByteRange, owner: Owner) -> DefIndex {
        self.deps.push((Vec::new(), Vec::new()));
        self.hir.defs.push(Def {
            name,
            name_span,
            params: Range::default(),
            body: ExprId(0),
            annotation: None,
            exposed: false,
            owner,
        })
    }

    /// Whether definition `idx`, at node `d`, is inside an item the parser reported an error
    /// in: then it is bound with the poison body and no annotation, so its uses add nothing
    /// (I6).
    fn poisoned_body(&mut self, idx: DefIndex, d: NodeId) -> bool {
        let t = self.c.tree;
        if !t.node(d).errored() {
            return false;
        }
        self.hir.defs[idx].body = self.push_expr(ExprKind::Error, t.extent(d));
        true
    }

    /// Lowers definition `idx`'s parameters and body from its `ValueDecl` node `d`, checked
    /// against its annotation.
    fn body(&mut self, idx: DefIndex, d: NodeId, annotation: Option<AnnId>) {
        self.current = Some(idx);
        let (params, body) = self.function(d, false);
        let (name, name_span) = (self.hir.defs[idx].name, self.hir.defs[idx].name_span);
        self.check_annotation(annotation, params.len as usize, name, name_span);
        let def = &mut self.hir.defs[idx];
        def.params = params;
        def.body = body;
        def.annotation = annotation;
    }

    /// An annotation's type, and its context recorded (`names.context`).
    fn annotation(&mut self, a: ast::Annotation<'_>) -> Option<AnnId> {
        let tipe = a.tipe()?;
        let ann = self.ty(tipe);
        let mut written = Vec::new();
        if let Some(context) = a.context() {
            context.constraints_into(&mut written);
        }
        let constraints = written.iter().map(|&c| self.c.tree.extent(c)).collect();
        let tipe_start = self.c.tree.extent(tipe).start;
        self.hir.written_contexts.push((ann, WrittenContext { constraints, tipe: tipe_start }));
        if let Some(context) = a.context() {
            let mut vars = Vec::new();
            self.type_vars(tipe, &mut vars);
            let within = |v| vars.iter().any(|&(x, _)| x == v);
            let constraints = self.context(context, within, messages::Constrained::Annotation);
            if !constraints.is_empty() {
                debug_assert!(self.hir.contexts.last().is_none_or(|c| c.0 < ann), "sorted");
                self.hir.contexts.push((ann, constraints));
            }
        }
        Some(ann)
    }

    fn push_ann(&mut self, kind: AnnKind, at: ByteRange) -> AnnId {
        self.hir.ann_span.push(at);
        self.hir.anns.push(kind)
    }
    // ---- ordering ----

    fn order(&mut self) {
        let n = self.hir.defs.len();
        let all: Vec<Vec<u32>> = (0..n)
            .map(|i| {
                self.deps[DefIndex::from_usize(i)].0.iter().map(|d| d.index() as u32).collect()
            })
            .collect();
        let sccs = graph::sccs(&all);
        for scc in sccs.cycles() {
            // Direct references from zero-parameter definitions, within the component.
            let local: HashMap<u32, u32> =
                scc.iter().enumerate().map(|(k, &d)| (d, k as u32)).collect();
            let direct: Vec<Vec<u32>> = scc
                .iter()
                .map(|&d| {
                    let def = &self.hir.defs[DefIndex::from_usize(d as usize)];
                    if def.params.len > 0 {
                        return Vec::new();
                    }
                    self.deps[DefIndex::from_usize(d as usize)]
                        .1
                        .iter()
                        .filter_map(|x| local.get(&(x.index() as u32)).copied())
                        .collect()
                })
                .collect();
            let subs = graph::sccs(&direct);
            for sub in subs.cycles() {
                // The component's first member (members are ascending).
                let first = DefIndex::from_usize(scc[sub[0] as usize] as usize);
                let def = self.hir.defs[first];
                let msg = messages::cyclic_value(self.text(def.name));
                self.names(codes::CYCLIC_VALUE, def.name_span, msg);
            }
        }
        self.hir.set_sccs(sccs.iter().enumerate().map(|(c, scc)| {
            (scc.iter().map(|&d| DefIndex::from_usize(d as usize)), sccs.cyclic(c))
        }));
    }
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

/// nuni's own: without `Platform` and its modules, and with the classes that types derive.
const OWN_IMPORTS: [ImportSpec; 9] = {
    let [basics, debug, list, maybe, result, string, char, tuple, ..] = DEFAULT_IMPORTS;
    let codec = spec("Codec", None, &[("Encode", false), ("Decode", false)]);
    [basics, debug, list, maybe, result, string, char, tuple, codec]
};

/// The imports every module of `package` gets implicitly: none in elm/core
/// (`Parse/Module.hs:80`), Elm's eleven defaults elsewhere. The driver builds the import graph
/// from them and canonicalization resolves names with them, so the two agree.
pub fn default_imports(package: &str, platform: bool) -> &'static [ImportSpec] {
    match package {
        "elm/core" => &[],
        _ if platform => &DEFAULT_IMPORTS,
        _ => &OWN_IMPORTS,
    }
}

/// An entry of an `exposing` list with its byte range.
type ExposedAt = (env::Exposed, ByteRange);

/// Canonicalizes one module.
pub fn canonicalize(c: &ModuleInput<'_>) -> (Hir, Vec<Diagnostic>) {
    let mut l = Lower {
        c,
        hir: Hir::new(c.module),
        diags: Vec::new(),
        foreign: Foreign::new(),
        top: HashMap::default(),
        top_types: HashMap::default(),
        top_ctors: HashMap::default(),
        top_classes: HashMap::default(),
        members: Vec::new(),
        scope: Vec::new(),
        in_scope: HashMap::default(),
        deps: IndexVec::new(),
        current: None,
        lambda_depth: 0,
        scratch: Vec::new(),
        op_chars: std::cell::Cell::default(),
        name_at: std::cell::Cell::new(0),
        own_ctor_arity: Vec::new(),
        let_frames: Vec::new(),
        let_node_of: HashMap::default(),
        poisoned: Default::default(),
        literal_ids: HashMap::default(),
        es_text: Vec::new(),
        nameless_flagged: false,
    };
    l.module();
    let Lower { hir, mut diags, .. } = l;
    diags.retain(|d| !inside(&hir.flagged, ByteRange::new(d.primary.start, d.primary.end)));
    (hir, diags)
}
