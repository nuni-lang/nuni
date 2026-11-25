//! Canonical annotations (`AnnKind`) as types (`TypeNode`): unions by canonical name, aliases
//! with their expansion (`TypeNode::Alias`), for the interface and for the port checks. An
//! imported alias expands by copying its body from the defining interface's table with the
//! parameters substituted.

use nuni_base::hash::FxHashMap as HashMap;
use nuni_base::{Interner, ModuleId, Symbol};
use nuni_ir::{
    AliasType, AnnId, AnnKind, Class, GlobalRef, Hir, Interface, ItemKind, ModuleName, RecordType,
    TyCon, TypeId, TypeNode, TypeTable, TypeView,
};

/// The deepest alias expansion followed; beyond it the type is the poison type (aliases are
/// acyclic, so only absurd chains reach it).
const MAX_DEPTH: u32 = 1_000;

/// The canonical name of a type head (a union or an alias).
pub(crate) fn tycon(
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
pub(crate) struct TypeBuilder<'a> {
    hir: &'a Hir,
    interfaces: &'a HashMap<ModuleId, &'a Interface>,
    module: ModuleId,
    interner: &'a Interner,
    canonical: ModuleName,
    table: TypeTable,
    /// Alias expansions by (alias, arguments): types are DAGs, and an alias used twice in
    /// another's body must not be expanded twice (`type alias A2 = ( A1, A1 )` chains).
    expanded: HashMap<(GlobalRef, Vec<TypeId>), TypeId>,
    /// Records built by merging an extension that was a record: written with an extension,
    /// so extensible to Elm's canonical (pre-solve) types, which the port check reads.
    merged: Vec<TypeId>,
}

impl<'a> TypeBuilder<'a> {
    pub(crate) fn new(
        hir: &'a Hir,
        interfaces: &'a HashMap<ModuleId, &'a Interface>,
        module: ModuleId,
        interner: &'a Interner,
        canonical: ModuleName,
    ) -> Self {
        Self::with_table(hir, interfaces, module, interner, canonical, TypeTable::default())
    }

    /// A builder adding to `table`.
    pub(crate) fn with_table(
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
            expanded: HashMap::default(),
            merged: Vec::new(),
        }
    }

    pub(crate) fn table(&self) -> &TypeTable {
        &self.table
    }

    pub(crate) fn into_table(self) -> TypeTable {
        self.table
    }

    pub(crate) fn text(&self, s: Symbol) -> &str {
        self.interner.resolve(s)
    }

    fn var(&mut self, name: Symbol) -> TypeId {
        let class = Class::of_name(self.interner.resolve(name));
        self.table.intern(TypeNode::Var { id: 0, class, name: Some(name) })
    }

    /// An annotation as a type.
    pub(crate) fn ann(&mut self, a: AnnId) -> TypeId {
        self.ann_in(a, &[], 0)
    }

    fn ann_in(&mut self, a: AnnId, subst: &[(Symbol, TypeId)], depth: u32) -> TypeId {
        if depth > MAX_DEPTH {
            return self.table.intern(TypeNode::Error);
        }
        let hir = self.hir;
        let node = match hir.anns[a] {
            AnnKind::Var(v) => match subst.iter().find(|(n, _)| *n == v) {
                Some(&(_, t)) => return t,
                None => return self.var(v),
            },
            AnnKind::Unit => TypeNode::Unit,
            AnnKind::Error => TypeNode::Error,
            AnnKind::Arrow(x, y) => {
                let x = self.ann_in(x, subst, depth + 1);
                let y = self.ann_in(y, subst, depth + 1);
                TypeNode::Fn(x, y)
            }
            AnnKind::Tuple(r) => {
                let xs: Vec<TypeId> =
                    hir.extra(r).iter().map(|&x| self.ann_in(AnnId(x), subst, depth + 1)).collect();
                TypeNode::Tuple(xs.into_boxed_slice())
            }
            AnnKind::Record { fields, ext } => {
                let raw = hir.extra(fields);
                let mut fs: Vec<(Symbol, TypeId)> = raw
                    .chunks(2)
                    .map(|p| (Symbol::from_raw(p[0]), self.ann_in(AnnId(p[1]), subst, depth + 1)))
                    .collect();
                fs.sort_by_key(|(s, _)| *s);
                let ext = (ext != u32::MAX).then(|| {
                    let v = Symbol::from_raw(ext);
                    match subst.iter().find(|(n, _)| *n == v) {
                        Some(&(_, t)) => t,
                        None => self.var(v),
                    }
                });
                return self.record(fs, ext);
            }
            AnnKind::App { head, args } => {
                let g = hir.heads[head as usize];
                let args: Vec<TypeId> = hir
                    .extra(args)
                    .iter()
                    .map(|&x| self.ann_in(AnnId(x), subst, depth + 1))
                    .collect();
                let con = tycon(hir, self.interfaces, self.module, self.canonical, g);
                if g == GlobalRef::LIST || g.item.kind() == ItemKind::Union {
                    TypeNode::App(con, args)
                } else {
                    let actual = self.expand(g, &args, depth + 1);
                    TypeNode::Alias(Box::new(AliasType { con, args, actual }))
                }
            }
        };
        self.table.intern(node)
    }

    /// The expansion of alias `g` applied to `args`.
    fn expand(&mut self, g: GlobalRef, args: &[TypeId], depth: u32) -> TypeId {
        let key = (g, args.to_vec());
        if let Some(&t) = self.expanded.get(&key) {
            return t;
        }
        let t = self.expand_once(g, args, depth);
        self.expanded.insert(key, t);
        t
    }

    fn expand_once(&mut self, g: GlobalRef, args: &[TypeId], depth: u32) -> TypeId {
        let i = g.item.index() as usize;
        if g.module == self.module {
            let a = &self.hir.aliases[i];
            let subst: Vec<(Symbol, TypeId)> =
                a.params.iter().copied().zip(args.iter().copied()).collect();
            let body = a.body;
            self.ann_in(body, &subst, depth)
        } else {
            let iface = self.interfaces[&g.module];
            let a = &iface.aliases[i];
            let subst: Vec<(Symbol, TypeId)> =
                a.params.iter().copied().zip(args.iter().copied()).collect();
            let mut memo = HashMap::default();
            self.copy(&iface.types, a.body, &subst, &mut memo, depth)
        }
    }

    /// Copies a type from another table, substituting named variables.
    fn copy(
        &mut self,
        src: &TypeTable,
        t: TypeId,
        subst: &[(Symbol, TypeId)],
        memo: &mut HashMap<TypeId, TypeId>,
        depth: u32,
    ) -> TypeId {
        if let Some(&c) = memo.get(&t) {
            return c;
        }
        if depth > MAX_DEPTH {
            return self.table.intern(TypeNode::Error);
        }
        let node = match src.view(t) {
            TypeView::Var { name: Some(n), .. } if subst.iter().any(|(s, _)| *s == n) => {
                let to = subst.iter().find(|(s, _)| *s == n).expect("checked").1;
                memo.insert(t, to);
                return to;
            }
            v @ TypeView::Var { .. } => v.to_node(),
            TypeView::App(c, args) => TypeNode::App(
                c,
                args.iter().map(|&x| self.copy(src, x, subst, memo, depth + 1)).collect(),
            ),
            TypeView::Fn(a, b) => {
                let a = self.copy(src, a, subst, memo, depth + 1);
                let b = self.copy(src, b, subst, memo, depth + 1);
                TypeNode::Fn(a, b)
            }
            TypeView::Unit => TypeNode::Unit,
            TypeView::Error => TypeNode::Error,
            TypeView::Tuple(xs) => TypeNode::Tuple(
                xs.iter().map(|&x| self.copy(src, x, subst, memo, depth + 1)).collect(),
            ),
            TypeView::Record { fields, ext } => {
                let fields = fields
                    .iter()
                    .map(|&(f, x)| (f, self.copy(src, x, subst, memo, depth + 1)))
                    .collect();
                let ext = ext.map(|e| self.copy(src, e, subst, memo, depth + 1));
                let c = self.record(fields, ext);
                memo.insert(t, c);
                return c;
            }
            TypeView::Alias { con, args, actual } => {
                let args =
                    args.iter().map(|&x| self.copy(src, x, subst, memo, depth + 1)).collect();
                let actual = self.copy(src, actual, subst, memo, depth + 1);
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
    /// anything else is the poison type (elm 0.19.1 crashes there; M4 CP4 reports it).
    /// `fields` are sorted by symbol.
    fn record(&mut self, fields: Vec<(Symbol, TypeId)>, ext: Option<TypeId>) -> TypeId {
        let Some(e) = ext else {
            return self.table.intern(TypeNode::Record(Box::new(RecordType { fields, ext: None })));
        };
        let e = self.dealias(e);
        let node = match self.table.view(e) {
            TypeView::Var { .. } | TypeView::Error => {
                TypeNode::Record(Box::new(RecordType { fields, ext: Some(e) }))
            }
            TypeView::Record { fields: sub, ext: sub_ext } => {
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
                let id = self.table.intern(TypeNode::Record(Box::new(RecordType {
                    fields: merged,
                    ext: sub_ext,
                })));
                self.merged.push(id);
                return id;
            }
            _ => TypeNode::Error,
        };
        self.table.intern(node)
    }

    /// Whether `t` is a record that was written with an extension (see `merged`), though the
    /// table holds it flat.
    pub(crate) fn written_extensible(&self, t: TypeId) -> bool {
        self.merged.contains(&t)
    }

    /// The poison type.
    pub(crate) fn error(&mut self) -> TypeId {
        self.table.intern(TypeNode::Error)
    }

    /// Follows aliases to the type they stand for.
    pub(crate) fn dealias(&self, mut t: TypeId) -> TypeId {
        while let TypeView::Alias { actual, .. } = self.table.view(t) {
            t = actual;
        }
        t
    }
}
