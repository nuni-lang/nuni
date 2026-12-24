//! Types: the hash-consed [`TypeTable`] every phase after canonicalization shares, its
//! nodes and views, type constructors and classes, and schemes.

use elmx_base::hash::FxHashMap as HashMap;
use elmx_base::{IndexVec, Symbol};

use crate::*;

/// A type constructor, by canonical name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TyCon {
    /// Package author (`elm`).
    pub author: Symbol,
    /// Package project (`core`).
    pub project: Symbol,
    /// Module (`Basics`).
    pub module: Symbol,
    /// Type name (`Int`).
    pub name: Symbol,
}

impl TyCon {
    /// `elm/core:Basics.Int`.
    pub const INT: TyCon = TyCon::core(Symbol::BASICS, Symbol::INT);
    /// `elm/core:Basics.Float`.
    pub const FLOAT: TyCon = TyCon::core(Symbol::BASICS, Symbol::FLOAT);
    /// `elm/core:String.String`.
    pub const STRING: TyCon = TyCon::core(Symbol::STRING, Symbol::STRING);
    /// `elm/core:Char.Char`.
    pub const CHAR: TyCon = TyCon::core(Symbol::CHAR, Symbol::CHAR);
    /// `Basics.Bool`.
    pub const BOOL: TyCon = TyCon::core(Symbol::BASICS, Symbol::BOOL);
    /// `List.List`, the built-in list type.
    pub const LIST: TyCon = TyCon::core(Symbol::LIST, Symbol::LIST);
    /// `Maybe.Maybe`.
    pub const MAYBE: TyCon = TyCon::core(Symbol::MAYBE, Symbol::MAYBE);
    /// `Platform.Cmd.Cmd`.
    pub const CMD: TyCon = TyCon::core(Symbol::PLATFORM_CMD, Symbol::CMD);
    /// `Platform.Sub.Sub`.
    pub const SUB: TyCon = TyCon::core(Symbol::PLATFORM_SUB, Symbol::SUB);
    /// `Platform.Task`.
    pub const TASK: TyCon = TyCon::core(Symbol::PLATFORM, Symbol::TASK);
    /// `Platform.Router`.
    pub const ROUTER: TyCon = TyCon::core(Symbol::PLATFORM, Symbol::ROUTER);
    /// `Basics.Never`.
    pub const NEVER: TyCon = TyCon::core(Symbol::BASICS, Symbol::NEVER);

    const fn core(module: Symbol, name: Symbol) -> TyCon {
        TyCon { author: Symbol::ELM, project: Symbol::CORE, module, name }
    }
}

/// A constrained type-variable class.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// `number`.
    Number,
    /// `comparable`.
    Comparable,
    /// `appendable`.
    Appendable,
    /// `compappend`.
    CompAppend,
}

impl Class {
    /// Elm's class-by-prefix rule (`compiler/src/Data/Name.hs:164-174`).
    pub fn of_name(name: &str) -> Option<Class> {
        [
            ("number", Class::Number),
            ("comparable", Class::Comparable),
            ("appendable", Class::Appendable),
            ("compappend", Class::CompAppend),
        ]
        .into_iter()
        .find(|(p, _)| name.starts_with(p))
        .map(|(_, c)| c)
    }

    /// The class's name, also its printing prefix.
    pub fn name(self) -> &'static str {
        match self {
            Class::Number => "number",
            Class::Comparable => "comparable",
            Class::Appendable => "appendable",
            Class::CompAppend => "compappend",
        }
    }
}

/// A node of the hash-consed type table.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeNode {
    /// A type variable: an identity unique within the table, and its class.
    Var {
        /// The identity.
        id: u32,
        /// The class.
        class: Option<Class>,
        /// The written name, for annotated (rigid) variables.
        name: Option<Symbol>,
    },
    /// A union type applied to arguments.
    App(TyCon, Vec<TypeId>),
    /// `a -> b`.
    Fn(TypeId, TypeId),
    /// `()`.
    Unit,
    /// A 2- or 3-tuple.
    Tuple(Box<[TypeId]>),
    /// A record.
    Record(Box<RecordType>),
    /// An alias applied to arguments, wrapping its expansion.
    Alias(Box<AliasType>),
    /// The poison type of erroneous parts; unifies with anything.
    Error,
}

/// A record type: fields sorted by symbol, and the extension (a variable), if any.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct RecordType {
    /// Fields, sorted by symbol.
    pub fields: Vec<(Symbol, TypeId)>,
    /// The extension.
    pub ext: Option<TypeId>,
    /// Written with an extension that a record filled (an extensible alias applied to a
    /// record, flattened): extensible to Elm's pre-solve types, which the port check reads.
    /// Part of the node, so a record written flat stays a distinct node; ignored by type
    /// equality ([`alias_classes`]), printing and the parity harness.
    pub written_ext: bool,
}

/// An alias applied to arguments, with its expansion.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AliasType {
    /// The alias.
    pub con: TyCon,
    /// Arguments.
    pub args: Vec<TypeId>,
    /// The expansion.
    pub actual: TypeId,
}

/// A borrowed reading of one table node: what every consumer matches on. Children are
/// slices, so the table's storage can change without touching a reader (M4-D5).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TypeView<'a> {
    /// A type variable: its identity within the table, class and written name.
    Var {
        /// The identity.
        id: u32,
        /// The class.
        class: Option<Class>,
        /// The written name, for annotated (rigid) variables.
        name: Option<Symbol>,
    },
    /// A union type applied to arguments.
    App(TyCon, &'a [TypeId]),
    /// `a -> b`.
    Fn(TypeId, TypeId),
    /// `()`.
    Unit,
    /// A 2- or 3-tuple.
    Tuple(&'a [TypeId]),
    /// A record: fields sorted by symbol, and the extension, if any.
    Record {
        /// Fields, sorted by symbol.
        fields: &'a [(Symbol, TypeId)],
        /// The extension.
        ext: Option<TypeId>,
        /// See [`RecordType::written_ext`].
        written_ext: bool,
    },
    /// An alias applied to arguments, wrapping its expansion.
    Alias {
        /// The alias.
        con: TyCon,
        /// Arguments.
        args: &'a [TypeId],
        /// The expansion.
        actual: TypeId,
    },
    /// The poison type.
    Error,
}

impl TypeView<'_> {
    /// The node this view reads, owned (to build a modified copy).
    pub fn to_node(self) -> TypeNode {
        match self {
            TypeView::Var { id, class, name } => TypeNode::Var { id, class, name },
            TypeView::App(c, args) => TypeNode::App(c, args.to_vec()),
            TypeView::Fn(a, b) => TypeNode::Fn(a, b),
            TypeView::Unit => TypeNode::Unit,
            TypeView::Tuple(xs) => TypeNode::Tuple(xs.into()),
            TypeView::Record { fields, ext, written_ext } => {
                TypeNode::Record(Box::new(RecordType { fields: fields.to_vec(), ext, written_ext }))
            }
            TypeView::Alias { con, args, actual } => {
                TypeNode::Alias(Box::new(AliasType { con, args: args.to_vec(), actual }))
            }
            TypeView::Error => TypeNode::Error,
        }
    }
}

// 40 bytes: `App`'s `Vec` capacity holds the tag. Only one variant may keep a `Vec` inline, so
// the rarer structured types are boxed (a second inline `Vec` made every node 48 bytes, and
// W3 11% slower: a table holds one node per distinct type, and its dedup map another).
const _: () = assert!(size_of::<TypeNode>() <= 40);

/// A hash-consed type table: equal types have equal [`TypeId`]s.
///
/// A module's table is built by [`TypeTable::intern`]. An interface's table is *frozen*
/// ([`TypeTable::freeze`]): its nodes are copied from a hash-consed table, so they are already
/// distinct, it keeps no dedup map, and it is never interned into.
#[derive(Clone, Debug, Default)]
pub struct TypeTable {
    nodes: IndexVec<TypeId, TypeNode>,
    dedup: HashMap<TypeNode, TypeId>,
    frozen: bool,
    /// Whether `dedup` covers `nodes` ([`TypeTable::from_distinct`] defers it to the first
    /// [`TypeTable::intern`]).
    indexed: bool,
    /// Per node of a frozen table: whether it is ground (no variable or poison below it), and
    /// for a record whether its fields all are. Computed once by [`TypeTable::freeze`], so
    /// every importer of an interface reads it instead of rescanning the table.
    ground: Vec<(bool, bool)>,
}

impl TypeTable {
    /// A table of `nodes`, which must be pairwise distinct, that can still grow: its dedup
    /// map is built on the first [`TypeTable::intern`], so a table never interned into is
    /// never hashed (an interface whose module declares no types).
    pub fn from_distinct(nodes: Vec<TypeNode>) -> TypeTable {
        TypeTable {
            nodes: nodes.into_iter().collect(),
            dedup: HashMap::default(),
            frozen: false,
            indexed: false,
            ground: Vec::new(),
        }
    }

    /// The same table, frozen: its dedup map is dropped (interfaces keep only the nodes), and
    /// its ground bits computed ([`TypeTable::ground_bits`]). A node's children precede it.
    pub fn freeze(self) -> TypeTable {
        let mut t = TypeTable {
            nodes: self.nodes,
            dedup: HashMap::default(),
            frozen: true,
            indexed: false,
            ground: Vec::new(),
        };
        let mut g: Vec<(bool, bool)> = Vec::with_capacity(t.len());
        for i in 0..t.len() {
            let gr = |x: TypeId| g.get(x.0 as usize).is_some_and(|b| b.0);
            let bits = match t.view(TypeId(i as u32)) {
                TypeView::Var { .. } | TypeView::Error => (false, false),
                TypeView::Unit => (true, false),
                TypeView::Fn(a, b) => (gr(a) && gr(b), false),
                TypeView::App(_, xs) | TypeView::Tuple(xs) => (xs.iter().all(|&x| gr(x)), false),
                TypeView::Record { fields, ext, .. } => {
                    let fields_ground = fields.iter().all(|&(_, x)| gr(x));
                    (fields_ground && ext.is_none_or(gr), fields_ground)
                }
                TypeView::Alias { actual, .. } => {
                    g.get(actual.0 as usize).copied().unwrap_or_default()
                }
            };
            g.push(bits);
        }
        t.ground = g;
        t
    }

    /// Of a frozen table's node: whether it is ground, and for a record whether its fields
    /// all are; `(false, false)` for an unfrozen table.
    pub fn ground_bits(&self, id: TypeId) -> (bool, bool) {
        self.ground.get(id.0 as usize).copied().unwrap_or_default()
    }

    /// Interns a node. Panics on a frozen table (an internal invariant: interfaces are never
    /// extended).
    pub fn intern(&mut self, node: TypeNode) -> TypeId {
        assert!(!self.frozen, "interning into a frozen type table");
        if !self.indexed {
            self.indexed = true;
            for (id, n) in self.nodes.iter_enumerated() {
                self.dedup.insert(n.clone(), id);
            }
        }
        if let Some(&id) = self.dedup.get(&node) {
            return id;
        }
        if let TypeNode::Record(r) = &node {
            debug_assert!(
                r.ext
                    .is_none_or(|e| matches!(self.view(e), TypeView::Var { .. } | TypeView::Error)),
                "a record's extension is a variable, the poison type or absent (canonical records)"
            );
        }
        let id = self.nodes.push(node.clone());
        self.dedup.insert(node, id);
        id
    }

    /// Adds a type variable without hashing it. A variable is identified by its `id`, so
    /// equal-types-equal-IDs holds as long as each variable is added once; inference's freeze
    /// memo guarantees that. Only structural nodes need [`TypeTable::intern`].
    pub fn push_var(&mut self, id: u32, class: Option<Class>, name: Option<Symbol>) -> TypeId {
        assert!(!self.frozen, "pushing into a frozen type table");
        self.nodes.push(TypeNode::Var { id, class, name })
    }

    /// Follows aliases from `t` to the type they stand for.
    pub fn unalias(&self, mut t: TypeId) -> TypeId {
        while let TypeView::Alias { actual, .. } = self.view(t) {
            t = actual;
        }
        t
    }

    /// The node of `id`, read through a view (consumers never see the storage).
    pub fn view(&self, id: TypeId) -> TypeView<'_> {
        match &self.nodes[id] {
            &TypeNode::Var { id, class, name } => TypeView::Var { id, class, name },
            TypeNode::App(c, args) => TypeView::App(*c, args),
            &TypeNode::Fn(a, b) => TypeView::Fn(a, b),
            TypeNode::Unit => TypeView::Unit,
            TypeNode::Tuple(xs) => TypeView::Tuple(xs),
            TypeNode::Record(r) => {
                TypeView::Record { fields: &r.fields, ext: r.ext, written_ext: r.written_ext }
            }
            TypeNode::Alias(a) => TypeView::Alias { con: a.con, args: &a.args, actual: a.actual },
            TypeNode::Error => TypeView::Error,
        }
    }

    /// The number of distinct types.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Whether the table is empty.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }
}

/// Equality classes of a table's nodes modulo aliases: two types get the same class exactly
/// when they are equal once every alias is replaced by its expansion. One forward pass (every
/// table holds children before parents), hashing each node's tag and its children's classes;
/// an alias takes its expansion's class, and each variable is a class of its own. No node is
/// added, so it works on any table; recheck uses it on a module's.
pub fn alias_classes(table: &TypeTable) -> IndexVec<TypeId, u32> {
    #[derive(PartialEq, Eq, Hash)]
    enum Key {
        Var(u32),
        App(TyCon, Vec<u32>),
        Fn(u32, u32),
        Unit,
        Tuple(Vec<u32>),
        Record(Vec<(Symbol, u32)>, Option<u32>),
        Error,
    }
    let mut seen: HashMap<Key, u32> = HashMap::default();
    let mut class: IndexVec<TypeId, u32> = IndexVec::with_capacity(table.len());
    for i in 0..table.len() {
        let id = TypeId(i as u32);
        let of = |t: TypeId, class: &IndexVec<TypeId, u32>| {
            debug_assert!(t.0 < id.0, "children precede parents");
            class[t]
        };
        let key = match table.view(id) {
            TypeView::Alias { actual, .. } => {
                let c = of(actual, &class);
                class.push(c);
                continue;
            }
            TypeView::Var { .. } => Key::Var(id.0),
            TypeView::App(c, args) => Key::App(c, args.iter().map(|&a| of(a, &class)).collect()),
            TypeView::Fn(a, b) => Key::Fn(of(a, &class), of(b, &class)),
            TypeView::Unit => Key::Unit,
            TypeView::Tuple(xs) => Key::Tuple(xs.iter().map(|&a| of(a, &class)).collect()),
            TypeView::Record { fields, ext, .. } => Key::Record(
                fields.iter().map(|&(f, t)| (f, of(t, &class))).collect(),
                ext.map(|e| of(e, &class)),
            ),
            TypeView::Error => Key::Error,
        };
        let next = seen.len() as u32;
        class.push(*seen.entry(key).or_insert(next));
    }
    class
}

/// A type scheme: its quantified variables, a range of its owner's quantifier pool
/// ([`TypedIr::quants`], [`Interface::quants`]), and the type. Skolems of an annotated
/// definition are frozen to its quantifiers, so a body's type compares with `ty` directly.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Scheme {
    /// Quantified variables (`Var` nodes of the owner's table), in instantiation order.
    pub quant: Range<TypeId>,
    /// The type.
    pub ty: TypeId,
}

/// The quantifiers of `s` in `pool`.
pub(crate) fn quantifiers_in(pool: &[TypeId], s: Scheme) -> &[TypeId] {
    &pool[s.quant.as_usize()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alias_classes_equate_types_equal_after_expansion() {
        let mut t = TypeTable::default();
        let int = t.intern(TypeNode::App(TyCon::INT, Vec::new()));
        let float = t.intern(TypeNode::App(TyCon::FLOAT, Vec::new()));
        let age_con = TyCon { name: Symbol::from_raw(9_001), ..TyCon::INT };
        let age = t.intern(TypeNode::Alias(Box::new(AliasType {
            con: age_con,
            args: Vec::new(),
            actual: int,
        })));
        let list = |t: &mut TypeTable, x| {
            t.intern(TypeNode::App(TyCon { name: Symbol::LIST, ..TyCon::INT }, vec![x]))
        };
        let (list_int, list_age, list_float) =
            (list(&mut t, int), list(&mut t, age), list(&mut t, float));
        let a = t.push_var(1, None, None);
        let b = t.push_var(2, None, None);
        let c = alias_classes(&t);
        assert_ne!(list_int, list_age, "different nodes");
        assert_eq!(c[list_int], c[list_age], "equal modulo the alias");
        assert_ne!(c[list_int], c[list_float]);
        assert_eq!(c[age], c[int]);
        assert_ne!(c[a], c[b], "every variable is its own class");
    }

    #[test]
    fn a_record_written_with_an_extension_stays_distinct_but_equal() {
        // The port check rejects `Named { age : Int }` and accepts `{ age : Int, name : … }`:
        // hash-consing must not merge them, and type equality must not tell them apart.
        let mut t = TypeTable::default();
        let int = t.intern(TypeNode::App(TyCon::INT, Vec::new()));
        let fields = vec![(Symbol::from_raw(9_001), int), (Symbol::from_raw(9_002), int)];
        let rec = |t: &mut TypeTable, written_ext| {
            let r = RecordType { fields: fields.clone(), ext: None, written_ext };
            t.intern(TypeNode::Record(Box::new(r)))
        };
        let (flat, merged) = (rec(&mut t, false), rec(&mut t, true));
        assert_ne!(flat, merged);
        assert!(matches!(t.view(merged), TypeView::Record { written_ext: true, .. }));
        let c = alias_classes(&t);
        assert_eq!(c[flat], c[merged]);
    }
}
