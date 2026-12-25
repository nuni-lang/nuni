//! The HIR identifies uses. The syntax tree supplies the pieces it leaves out, such as
//! exposing lists, qualifiers and the second spelling of an annotated name.

use std::collections::{BTreeMap, HashMap};

use nuni_base::{ByteRange, ModuleId, NO_NAME, Symbol};
use nuni_driver::{ModuleOutcome, Project, ProjectResult};
use nuni_ir::{AnnKind, ExprKind, GlobalRef, Hir, ItemKind, ItemRef, LocalId, Owner, PatId, PatKind};
use nuni_syntax::{NodeId, SyntaxTree, TokenKind as T, ast};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Target {
    Module(ModuleId),
    Global(GlobalRef),
    Local(ModuleId, LocalId),
}

impl Target {
    pub fn module(self) -> ModuleId {
        match self {
            Self::Module(m) | Self::Local(m, _) => m,
            Self::Global(g) => g.module,
        }
    }
}

pub(super) struct Definition {
    pub name: Symbol,
    pub at: ByteRange,
    pub extent: ByteRange,
    pub doc: Option<ByteRange>,
    pub scope: Option<ByteRange>,
}

#[derive(Default)]
pub(super) struct Names {
    pub sites: BTreeMap<ByteRange, Target>,
    pub defs: HashMap<Target, Definition>,
    pub prefixes: BTreeMap<String, ModuleId>,
    pub imported: Vec<Target>,
}

fn token(tree: &SyntaxTree, k: u32) -> ByteRange {
    let (start, end) = tree.tokens.range(k);
    ByteRange::new(start, end)
}

pub(super) fn text(m: &ModuleOutcome, at: ByteRange) -> &str {
    std::str::from_utf8(&m.source.bytes()[at.as_usize()]).unwrap_or_default()
}

impl Names {
    pub fn at(&self, pos: u32) -> Option<(ByteRange, Target)> {
        self.sites
            .iter()
            .find(|(at, _)| at.start <= pos && pos < at.end)
            .or_else(|| self.sites.iter().find(|(at, _)| at.end == pos))
            .map(|(&at, &target)| (at, target))
    }

    pub fn collect(project: &Project, result: &ProjectResult, m: &ModuleOutcome) -> Self {
        let mut names = Self::default();
        let Some(tree) = &m.tree else { return names };
        let module = ast::Module::of(tree);
        if let Some(header) = module.header()
            && let Some(k) = header.name().and_then(|n| n.name())
        {
            let at = token(tree, k);
            let name = result.interfaces[m.id.0 as usize].canonical.module;
            names.define(Target::Module(m.id), name, at);
            names.exposing(m, result, m.id, header.exposing());
        }
        let imported = |name: &str| {
            m.imports.iter().copied().find(|id| {
                let imported = &result.modules[id.0 as usize];
                let package = &project.packages[m.package];
                package.name_of(imported.package, &imported.name) == name
            })
        };
        for spec in nuni_driver::defaults_of(project, m.package) {
            if let Some(id) = imported(spec.module) {
                names.prefixes.insert(spec.alias.unwrap_or(spec.module).into(), id);
                names.expose(result, id, spec.open, spec.types.iter().copied());
            }
        }
        let mut imports = Vec::new();
        module.imports_into(&mut imports);
        for node in imports {
            let Some(i) = ast::Import::cast(tree, node) else { continue };
            let Some(k) = i.name().and_then(|n| n.name()) else { continue };
            let at = token(tree, k);
            let Some(id) = imported(text(m, at)) else { continue };
            names.sites.insert(at, Target::Module(id));
            let prefix = i.alias().and_then(|a| a.name()).map_or(at, |k| token(tree, k));
            names.sites.insert(prefix, Target::Module(id));
            names.prefixes.insert(text(m, prefix).into(), id);
            names.exposing(m, result, id, i.exposing());
        }
        if let Some(t) = &m.typed {
            names.hir(m, tree, &t.hir);
        }
        names.declarations(tree);
        names
    }

    fn expose<'a>(
        &mut self,
        result: &ProjectResult,
        id: ModuleId,
        all: bool,
        items: impl Iterator<Item = (&'a str, bool)>,
    ) {
        let iface = &result.interfaces[id.0 as usize];
        let items: BTreeMap<_, _> = items.collect();
        for &(name, item) in &iface.by_name {
            let exposed = if item.kind() == ItemKind::Ctor {
                let union = iface.ctors[item.index() as usize].union;
                let name = iface.unions[union as usize].name;
                items.get(result.interner.resolve(name)) == Some(&true)
            } else {
                items.contains_key(result.interner.resolve(name))
            };
            if all || exposed {
                self.imported.push(Target::Global(GlobalRef { module: id, item }));
            }
        }
    }

    fn exposing(
        &mut self,
        m: &ModuleOutcome,
        result: &ProjectResult,
        id: ModuleId,
        list: Option<ast::Exposing<'_>>,
    ) {
        let Some(list) = list else { return };
        let tree = list.syntax().tree();
        let mut nodes = Vec::new();
        list.items_into(&mut nodes);
        let mut entries = Vec::new();
        for node in nodes {
            let Some(e) = ast::ExposedName::cast(tree, node) else { continue };
            let Some(k) = e.name() else { continue };
            let at = token(tree, k);
            let name = text(m, at);
            entries.push((name, e.all().is_some()));
            let iface = &result.interfaces[id.0 as usize];
            if let Some(&(_, item)) = iface.by_name.iter().find(|&&(s, item)| {
                item.kind() != ItemKind::Ctor && result.interner.resolve(s) == name
            }) {
                self.sites.insert(at, Target::Global(GlobalRef { module: id, item }));
            }
        }
        if id != m.id {
            self.expose(result, id, list.exposes_all(), entries.into_iter());
        }
    }

    fn define(&mut self, target: Target, name: Symbol, at: ByteRange) {
        if name == NO_NAME {
            return;
        }
        self.sites.insert(at, target);
        self.defs.insert(target, Definition { name, at, extent: at, doc: None, scope: None });
    }

    fn hir(&mut self, m: &ModuleOutcome, tree: &SyntaxTree, h: &Hir) {
        let local = |i| Target::Local(m.id, i);
        let global = |kind, index| {
            Target::Global(GlobalRef { module: m.id, item: ItemRef::new(kind, index as u32) })
        };
        for (i, &(name, at)) in h.locals.iter_enumerated() {
            self.define(local(i), name, at);
        }
        for (i, d) in h.defs.iter_enumerated() {
            // A method's definition is its method, defined below.
            if matches!(d.owner, Owner::Module) {
                self.define(global(ItemKind::Value, i.0 as usize), d.name, d.name_span);
            }
            for p in h.ids(d.params) {
                self.pattern(h, p, h.expr_span[d.body]);
            }
        }
        for (i, d) in h.other_values.iter().enumerate() {
            self.define(global(ItemKind::Value, h.defs.len() + i), d.name, d.name_span);
        }
        for (i, d) in h.aliases.iter().enumerate() {
            self.define(global(ItemKind::Alias, i), d.name, d.name_span);
        }
        let mut ctor = 0;
        for (i, d) in h.unions.iter().enumerate() {
            self.define(global(ItemKind::Union, i), d.name, d.name_span);
            for c in &d.ctors {
                self.define(global(ItemKind::Ctor, ctor), c.name, c.name_span);
                ctor += 1;
            }
        }
        self.classes(m, tree, h);
        for (e, &kind) in h.exprs.iter_enumerated() {
            let at = h.expr_span[e];
            match kind {
                ExprKind::Local(i) => {
                    self.sites.insert(at, local(i));
                }
                ExprKind::Global(g) => self.usage(m, at, g),
                ExprKind::Lambda { params, body } => {
                    for p in h.ids(params) {
                        self.pattern(h, p, h.expr_span[body]);
                    }
                }
                ExprKind::Case { branches, .. } => {
                    for (p, body) in h.pairs(branches) {
                        self.pattern(h, p, h.expr_span[body]);
                    }
                }
                ExprKind::Let { defs, .. } => {
                    for i in h.ids(defs) {
                        let d = h.let_defs[i];
                        if let Some(l) = d.local {
                            self.scope(m.id, l, at);
                        }
                        if let Some(p) = d.pattern {
                            self.pattern(h, p, at);
                        }
                        for p in h.ids(d.params) {
                            self.pattern(h, p, h.expr_span[d.body]);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut head = |at: ByteRange, index: u32| {
            let k = tree.tokens.start.partition_point(|&s| s < at.start);
            if k < tree.tokens.len() {
                self.usage(m, token(tree, k as u32), h.heads[index as usize]);
            }
        };
        for (p, kind) in h.pats.iter_enumerated() {
            if let PatKind::Ctor { head: i, .. } = kind {
                head(h.pat_span[p], *i);
            }
        }
        for (a, kind) in h.anns.iter_enumerated() {
            if let AnnKind::App { head: i, .. } = kind {
                head(h.ann_span[a], *i);
            }
        }
    }

    /// Classes and their methods, and where they and the types of instances are named.
    fn classes(&mut self, m: &ModuleOutcome, tree: &SyntaxTree, h: &Hir) {
        let global = |kind, index: usize| {
            Target::Global(GlobalRef { module: m.id, item: ItemRef::new(kind, index as u32) })
        };
        // The first name from `from` on.
        let name = |from: u32| {
            let k = tree.tokens.start.partition_point(|&s| s < from);
            let mut rest = k as u32..tree.tokens.len() as u32;
            let upper = [T::UpperName, T::QualUpper];
            rest.find(|&k| upper.contains(&tree.token_kind(k))).map(|k| token(tree, k))
        };
        let mut uses: Vec<(u32, GlobalRef)> = Vec::new();
        let mut method = 0;
        for (i, c) in h.classes.iter().enumerate() {
            self.define(global(ItemKind::Class, i), c.name, c.name_span);
            uses.extend(c.supers.iter().map(|s| (s.span.start, s.class)));
            for d in &c.methods {
                let key = global(ItemKind::Method, method);
                self.define(key, d.name, d.name_span);
                if let Some(d) = d.default {
                    self.sites.insert(h.defs[d].name_span, key);
                }
                method += 1;
            }
        }
        for i in &h.instances {
            uses.push((i.span.start, i.class));
            uses.extend(i.context.iter().map(|c| (c.span.start, c.class)));
            for &(method, d) in &i.methods {
                self.sites.insert(h.defs[d].name_span, Target::Global(method));
            }
            if let Some(class) = name(i.span.start) {
                uses.push((class.end, i.head));
            }
        }
        uses.extend(h.contexts.iter().flat_map(|c| &c.1).map(|c| (c.span.start, c.class)));
        uses.extend(h.unions.iter().flat_map(|u| &u.deriving).map(|&(c, at)| (at.start, c)));
        for (from, g) in uses {
            if let Some(at) = name(from) {
                self.usage(m, at, g);
            }
        }
    }

    fn usage(&mut self, m: &ModuleOutcome, at: ByteRange, g: GlobalRef) {
        if g == GlobalRef::LIST {
            if let Some(&id) = self.prefixes.get("List") {
                self.sites.insert(at, Target::Module(id));
            }
            return;
        }
        let mut name = at;
        if let Some((prefix, _)) = text(m, at).rsplit_once('.') {
            let end = at.start + prefix.len() as u32;
            self.sites.insert(ByteRange::new(at.start, end), Target::Module(g.module));
            name.start = end + 1;
        }
        self.sites.insert(name, Target::Global(g));
    }

    fn scope(&mut self, module: ModuleId, i: LocalId, scope: ByteRange) {
        if let Some(d) = self.defs.get_mut(&Target::Local(module, i)) {
            d.scope = Some(scope);
        }
    }

    fn pattern(&mut self, h: &Hir, root: PatId, scope: ByteRange) {
        let mut stack = vec![root];
        while let Some(p) = stack.pop() {
            match h.pats[p] {
                PatKind::Var(i) => self.scope(h.module, i, scope),
                PatKind::Alias(p, i) => {
                    self.scope(h.module, i, scope);
                    stack.push(p);
                }
                PatKind::Record(ids) => {
                    for i in h.ids(ids) {
                        self.scope(h.module, i, scope);
                    }
                }
                PatKind::Tuple(ps) | PatKind::List(ps) | PatKind::Ctor { args: ps, .. } => {
                    stack.extend(h.ids(ps))
                }
                PatKind::Cons(a, b) => stack.extend([a, b]),
                _ => {}
            }
        }
    }

    fn declarations(&mut self, tree: &SyntaxTree) {
        for i in 0..tree.nodes.len() {
            let id = NodeId(i as u32);
            let (name, doc) = if let Some(v) = ast::ValueDecl::cast(tree, id) {
                let name = v.name_token();
                if let (Some(k), Some(a)) = (name, v.annotation().and_then(|a| a.name())) {
                    let (at, ann) = (token(tree, k), token(tree, a));
                    if let Some(&key) = self.sites.get(&at).or_else(|| self.sites.get(&ann)) {
                        self.sites.insert(ann, key);
                        self.sites.insert(at, key);
                    }
                }
                (name, v.doc())
            } else if let Some(a) = ast::TypeAlias::cast(tree, id) {
                (a.name(), a.doc())
            } else if let Some(u) = ast::CustomType::cast(tree, id) {
                (u.name(), u.doc())
            } else if let Some(c) = ast::ClassDecl::cast(tree, id) {
                (c.name(), c.doc())
            } else if let Some(c) = ast::Variant::cast(tree, id) {
                (c.name(), None)
            } else if let Some(p) = ast::PortDecl::cast(tree, id) {
                (p.name(), p.doc())
            } else if let Some(h) = ast::ModuleHeader::cast(tree, id) {
                (h.name().and_then(|n| n.name()), h.doc())
            } else {
                continue;
            };
            if let Some(k) = name
                && let Some(key) = self.sites.get(&token(tree, k))
                && let Some(d) = self.defs.get_mut(key)
                // Not an instance's method, which is defined in its class.
                && tree.extent(id).start <= d.at.start
                && d.at.end <= tree.extent(id).end
            {
                d.extent = tree.extent(id);
                d.doc = doc.map(|k| token(tree, k));
            }
        }
    }
}
