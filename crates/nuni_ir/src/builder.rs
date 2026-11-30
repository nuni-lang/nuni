//! Canonical annotations (`AnnKind`) as types (`TypeNode`): unions by canonical name, aliases
//! with their expansion (`TypeNode::Alias`), for the interface and for the port checks. An
//! imported alias expands by copying its body from the defining interface's table with the
//! parameters substituted.
//!
//! The built type's depth is bounded as inference bounds its own (architecture I5): a node
//! `MAX_TYPE_DEPTH` or more edges from the root of the annotation is cut to the poison type,
//! an alias node counting one over its arguments and expansion. The bound is checked on the
//! way down, against the position being built, so the recursion stays within the depth, and
//! on the way up, against the depth of what a substitution or a memo brings in. Arrow spines
//! are walked iteratively. A builder that cut says where it first did ([`TypeBuilder::cut`]);
//! its caller reports the one `Limit`.

use crate::{
    AliasType, AnnId, AnnKind, Class, GlobalRef, Hir, Interface, ItemKind, ModuleName, RecordType,
    TyCon, TypeId, TypeNode, TypeTable, TypeView,
};
use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Idx, Interner, MAX_TYPE_DEPTH, ModuleId, Symbol};

/// The canonical name of a type head (a union or an alias).
pub fn tycon(
    hir: &Hir,
    interfaces: &HashMap<ModuleId, &Interface>,
    module: ModuleId,
    canonical: ModuleName,
    g: GlobalRef,
) -> TyCon {
    if g == GlobalRef::LIST {
        return TyCon {
            author: Symbol::ELM,
            project: Symbol::CORE,
            module: Symbol::LIST,
            name: Symbol::LIST,
        };
    }
    let i = g.item.index() as usize;
    let (canonical, name) = if g.module == module {
        let name = match g.item.kind() {
            ItemKind::Union => hir.unions[i].name,
            _ => hir.aliases[i].name,
        };
        (canonical, name)
    } else {
        let iface = interfaces[&g.module];
        let name = match g.item.kind() {
            ItemKind::Union => iface.unions[i].name,
            _ => iface.aliases[i].name,
        };
        (iface.canonical, name)
    };
    TyCon { author: canonical.author, project: canonical.project, module: canonical.module, name }
}

/// Builds types into a hash-consed table.
pub struct TypeBuilder<'a> {
    hir: &'a Hir,
    interfaces: &'a HashMap<ModuleId, &'a Interface>,
    module: ModuleId,
    interner: &'a Interner,
    canonical: ModuleName,
    table: TypeTable,
    /// Per `TypeId`: the edges from it to its deepest node, or [`UNKNOWN`].
    depths: Vec<u32>,
    /// Alias expansions by (alias, arguments): types are DAGs, and an alias used twice in
    /// another's body must not be expanded twice (`type alias A2 = ( A1, A1 )` chains). A cut
    /// expansion keeps its poison; the cut itself was recorded when it was made.
    expanded: HashMap<(GlobalRef, Vec<TypeId>), TypeId>,
    /// Whether a type was cut at the depth.
    cut: bool,
    /// The first annotation [`TypeBuilder::ann`] cut in.
    first_cut: Option<AnnId>,
}

const UNKNOWN: u32 = u32::MAX;

impl<'a> TypeBuilder<'a> {
    /// A builder with an empty table, for module `module` (`canonical`) of `hir`.
    pub fn new(
        hir: &'a Hir,
        interfaces: &'a HashMap<ModuleId, &'a Interface>,
        module: ModuleId,
        interner: &'a Interner,
        canonical: ModuleName,
    ) -> Self {
        Self::with_table(hir, interfaces, module, interner, canonical, TypeTable::default())
    }

    /// A builder adding to `table`.
    pub fn with_table(
        hir: &'a Hir,
        interfaces: &'a HashMap<ModuleId, &'a Interface>,
        module: ModuleId,
        interner: &'a Interner,
        canonical: ModuleName,
        table: TypeTable,
    ) -> Self {
        TypeBuilder {
            hir,
            interfaces,
            module,
            interner,
            canonical,
            table,
            depths: Vec::new(),
            expanded: HashMap::default(),
            cut: false,
            first_cut: None,
        }
    }

    /// The types built so far.
    pub fn table(&self) -> &TypeTable {
        &self.table
    }

    /// The table, built.
    pub fn into_table(self) -> TypeTable {
        self.table
    }

    /// The first annotation whose type was cut at the depth, if any was.
    pub fn cut(&self) -> Option<AnnId> {
        self.first_cut
    }

    /// An annotation as a type.
    pub fn ann(&mut self, a: AnnId) -> TypeId {
        let t = self.ann_in(a, &[], 0);
        if self.cut && self.first_cut.is_none() {
            self.first_cut = Some(a);
        }
        t
    }

    fn var(&mut self, name: Symbol) -> TypeId {
        let class = Class::of_name(self.interner.resolve(name));
        self.table.intern(TypeNode::Var { id: 0, class, name: Some(name) })
    }

    /// The poison type, for a node at or past the depth.
    fn cut_here(&mut self) -> TypeId {
        self.cut = true;
        self.table.intern(TypeNode::Error)
    }

    /// `t` placed `at` edges from the root: itself, or cut if its deepest node is then at or
    /// past the depth (what a substitution or a memo brings in was measured elsewhere).
    fn fit(&mut self, t: TypeId, at: u32) -> TypeId {
        if at.saturating_add(self.depth(t)) >= MAX_TYPE_DEPTH { self.cut_here() } else { t }
    }

    /// The edges from `t` to its deepest node, an alias node counting one over its arguments
    /// and expansion. Iterative: a type in the table may be deep.
    fn depth(&mut self, t: TypeId) -> u32 {
        if self.depths.len() < self.table.len() {
            self.depths.resize(self.table.len(), UNKNOWN);
        }
        if self.depths[t.index()] != UNKNOWN {
            return self.depths[t.index()];
        }
        let mut stack = vec![(t, false)];
        while let Some((x, children_done)) = stack.pop() {
            if self.depths[x.index()] != UNKNOWN {
                continue;
            }
            let view = self.table.view(x);
            if children_done {
                let deepest = children(view).map(|c| self.depths[c.index()]).max();
                self.depths[x.index()] = deepest.map_or(0, |d| d.saturating_add(1));
            } else {
                stack.push((x, true));
                stack.extend(
                    children(view)
                        .filter(|c| self.depths[c.index()] == UNKNOWN)
                        .map(|c| (c, false)),
                );
            }
        }
        self.depths[t.index()]
    }

    fn ann_in(&mut self, a: AnnId, subst: &[(Symbol, TypeId)], at: u32) -> TypeId {
        if at >= MAX_TYPE_DEPTH {
            return self.cut_here();
        }
        let hir = self.hir;
        let node = match hir.anns[a] {
            AnnKind::Var(v) => match subst.iter().find(|(n, _)| *n == v) {
                Some(&(_, t)) => return self.fit(t, at),
                None => return self.var(v),
            },
            AnnKind::Unit => TypeNode::Unit,
            AnnKind::Error => TypeNode::Error,
            AnnKind::Arrow(..) => {
                // The spine iteratively (architecture, "Spines"): arguments, then the result
                // at the end of the spine, then the arrows from the inside out.
                let (mut args, mut cur, mut k) = (Vec::new(), a, at);
                while let AnnKind::Arrow(x, y) = hir.anns[cur] {
                    if k >= MAX_TYPE_DEPTH {
                        break;
                    }
                    args.push(self.ann_in(x, subst, k + 1));
                    (cur, k) = (y, k + 1);
                }
                let mut t = self.ann_in(cur, subst, k);
                for x in args.into_iter().rev() {
                    t = self.table.intern(TypeNode::Fn(x, t));
                }
                return t;
            }
            AnnKind::Tuple(r) => {
                let xs: Vec<TypeId> = hir.ids(r).map(|x| self.ann_in(x, subst, at + 1)).collect();
                TypeNode::Tuple(xs.into_boxed_slice())
            }
            AnnKind::Record { fields, ext } => {
                let mut fs: Vec<(Symbol, TypeId)> = hir
                    .pairs(fields)
                    .map(|(name, a)| (name, self.ann_in(a, subst, at + 1)))
                    .collect();
                fs.sort_by_key(|(s, _)| *s);
                let ext = (ext != u32::MAX).then(|| {
                    let v = Symbol::from_raw(ext);
                    match subst.iter().find(|(n, _)| *n == v) {
                        Some(&(_, t)) => self.fit(t, at + 1),
                        None => self.var(v),
                    }
                });
                let r = self.record(fs, ext, false);
                // A merged extension's fields come from elsewhere.
                return self.fit(r, at);
            }
            AnnKind::App { head, args } => {
                let g = hir.heads[head as usize];
                let args: Vec<TypeId> =
                    hir.ids(args).map(|x| self.ann_in(x, subst, at + 1)).collect();
                let con = tycon(hir, self.interfaces, self.module, self.canonical, g);
                if g == GlobalRef::LIST || g.item.kind() == ItemKind::Union {
                    TypeNode::App(con, args)
                } else {
                    let actual = self.expand(g, &args, at + 1);
                    TypeNode::Alias(Box::new(AliasType { con, args, actual }))
                }
            }
        };
        self.table.intern(node)
    }

    /// The expansion of alias `g` applied to `args`, placed `at` edges from the root.
    fn expand(&mut self, g: GlobalRef, args: &[TypeId], at: u32) -> TypeId {
        let key = (g, args.to_vec());
        if let Some(&t) = self.expanded.get(&key) {
            return self.fit(t, at);
        }
        let t = self.expand_once(g, args, at);
        self.expanded.insert(key, t);
        t
    }

    fn expand_once(&mut self, g: GlobalRef, args: &[TypeId], at: u32) -> TypeId {
        let i = g.item.index() as usize;
        if g.module == self.module {
            let a = &self.hir.aliases[i];
            let subst: Vec<(Symbol, TypeId)> =
                a.params.iter().copied().zip(args.iter().copied()).collect();
            let body = a.body;
            self.ann_in(body, &subst, at)
        } else {
            let iface = self.interfaces[&g.module];
            let a = &iface.aliases[i];
            let subst: Vec<(Symbol, TypeId)> =
                a.params.iter().copied().zip(args.iter().copied()).collect();
            let mut memo = HashMap::default();
            self.copy(&iface.types, a.body, &subst, &mut memo, at)
        }
    }

    /// Copies a type from another table, substituting named variables, placed `at` edges
    /// from the root.
    fn copy(
        &mut self,
        src: &TypeTable,
        t: TypeId,
        subst: &[(Symbol, TypeId)],
        memo: &mut HashMap<TypeId, TypeId>,
        at: u32,
    ) -> TypeId {
        if at >= MAX_TYPE_DEPTH {
            return self.cut_here();
        }
        if let Some(&c) = memo.get(&t) {
            return self.fit(c, at);
        }
        let node = match src.view(t) {
            TypeView::Var { name: Some(n), .. } if subst.iter().any(|(s, _)| *s == n) => {
                let to = subst.iter().find(|(s, _)| *s == n).expect("checked").1;
                memo.insert(t, to);
                return self.fit(to, at);
            }
            v @ TypeView::Var { .. } => v.to_node(),
            TypeView::App(c, args) => TypeNode::App(
                c,
                args.iter().map(|&x| self.copy(src, x, subst, memo, at + 1)).collect(),
            ),
            TypeView::Fn(..) => {
                // The spine iteratively, as in `ann_in`.
                let (mut args, mut cur, mut k) = (Vec::new(), t, at);
                while let TypeView::Fn(x, y) = src.view(cur) {
                    if k >= MAX_TYPE_DEPTH {
                        break;
                    }
                    args.push(self.copy(src, x, subst, memo, k + 1));
                    (cur, k) = (y, k + 1);
                }
                let mut c = self.copy(src, cur, subst, memo, k);
                for x in args.into_iter().rev() {
                    c = self.table.intern(TypeNode::Fn(x, c));
                }
                memo.insert(t, c);
                return c;
            }
            TypeView::Unit => TypeNode::Unit,
            TypeView::Error => TypeNode::Error,
            TypeView::Tuple(xs) => TypeNode::Tuple(
                xs.iter().map(|&x| self.copy(src, x, subst, memo, at + 1)).collect(),
            ),
            TypeView::Record { fields, ext, written_ext } => {
                let fields = fields
                    .iter()
                    .map(|&(f, x)| (f, self.copy(src, x, subst, memo, at + 1)))
                    .collect();
                let ext = ext.map(|e| self.copy(src, e, subst, memo, at + 1));
                let c = self.record(fields, ext, written_ext);
                let c = self.fit(c, at);
                memo.insert(t, c);
                return c;
            }
            TypeView::Alias { con, args, actual } => {
                let args = args.iter().map(|&x| self.copy(src, x, subst, memo, at + 1)).collect();
                let actual = self.copy(src, actual, subst, memo, at + 1);
                TypeNode::Alias(Box::new(AliasType { con, args, actual }))
            }
        };
        let c = self.table.intern(node);
        memo.insert(t, c);
        c
    }

    /// A canonical record (`Type.hs` `variableToCanType`): an extension that is, through
    /// aliases, a record is merged in, its fields winning over these on a repeated name
    /// (`Map.union subFields canFields`); a variable or the poison type stays the extension;
    /// anything else is the poison type (elm 0.19.1 crashes there; M4 CP4 reports it). A
    /// merged record is marked `written_ext` (extensible to the port check). `fields` are
    /// sorted by symbol.
    fn record(
        &mut self,
        fields: Vec<(Symbol, TypeId)>,
        ext: Option<TypeId>,
        written_ext: bool,
    ) -> TypeId {
        let Some(e) = ext else {
            let r = RecordType { fields, ext: None, written_ext };
            return self.table.intern(TypeNode::Record(Box::new(r)));
        };
        let e = self.table.unalias(e);
        let node = match self.table.view(e) {
            TypeView::Var { .. } | TypeView::Error => {
                TypeNode::Record(Box::new(RecordType { fields, ext: Some(e), written_ext }))
            }
            TypeView::Record { fields: sub, ext: sub_ext, .. } => {
                // Both sorted by symbol: merge, the extension's field winning.
                let mut merged = Vec::with_capacity(fields.len() + sub.len());
                let (mut i, mut j) = (0, 0);
                while i < fields.len() || j < sub.len() {
                    match (fields.get(i), sub.get(j)) {
                        (Some(a), Some(b)) if a.0 == b.0 => {
                            merged.push(*b);
                            i += 1;
                            j += 1;
                        }
                        (Some(a), Some(b)) if a.0 < b.0 => {
                            merged.push(*a);
                            i += 1;
                        }
                        (Some(_), Some(b)) | (None, Some(b)) => {
                            merged.push(*b);
                            j += 1;
                        }
                        (Some(a), None) => {
                            merged.push(*a);
                            i += 1;
                        }
                        (None, None) => unreachable!("the loop condition"),
                    }
                }
                TypeNode::Record(Box::new(RecordType {
                    fields: merged,
                    ext: sub_ext,
                    written_ext: true,
                }))
            }
            _ => TypeNode::Error,
        };
        self.table.intern(node)
    }
}

/// The types a node points at.
fn children<'t>(view: TypeView<'t>) -> impl Iterator<Item = TypeId> + 't {
    let (list, fields, more) = match view {
        TypeView::App(_, xs) | TypeView::Tuple(xs) => (xs, &[][..], [None, None]),
        TypeView::Fn(a, b) => (&[][..], &[][..], [Some(a), Some(b)]),
        TypeView::Record { fields, ext, .. } => (&[][..], fields, [ext, None]),
        TypeView::Alias { args, actual, .. } => (args, &[][..], [Some(actual), None]),
        TypeView::Var { .. } | TypeView::Unit | TypeView::Error => (&[][..], &[][..], [None, None]),
    };
    list.iter().copied().chain(fields.iter().map(|&(_, f)| f)).chain(more.into_iter().flatten())
}
