//! Types: the hash-consed [`TypeTable`] every phase after canonicalization shares, its
//! nodes and views, type constructors and classes, and schemes.

use nuni_base::hash::{FxHashMap as HashMap, FxHashSet as HashSet};
use nuni_base::{IndexVec, Symbol};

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

    /// The type's own module: an instance for it lives there or in its class's module.
    pub fn home(self) -> ModuleName {
        ModuleName { author: self.author, project: self.project, module: self.module }
    }
}

/// The kind of a type variable or of a type constructor's parameter: `*`, the kind of
/// values' types, or `* -> … -> *`, a type constructor taking `arity` types (`List` is
/// `* -> *`). Kinds are inferred, never written (Jones, "A System of Constructor Classes", FPCA
/// 1993). A variable is applied to types only, never to type constructors, so its kind is
/// always of this form; a type constructor's own kind is its parameters' kinds then `*`, and may
/// be higher (`type T f = T (f Int)` is `(* -> *) -> *`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Kind(u32);

impl Kind {
    /// `*`.
    pub const STAR: Kind = Kind(0);

    /// The kind of a type constructor taking `arity` types.
    pub fn of_arity(arity: u32) -> Kind {
        Kind(arity)
    }

    /// How many types a type of this kind takes.
    pub fn arity(self) -> u32 {
        self.0
    }

    /// The kind of a type constructor whose parameters have `params`' kinds, written as a
    /// message shows it (`(* -> *) -> * -> *`).
    pub fn constructor(params: &[Kind]) -> String {
        let mut out = String::new();
        for &k in params {
            if k == Kind::STAR {
                out.push_str("* -> ");
            } else {
                out.push_str(&format!("({k}) -> "));
            }
        }
        out.push('*');
        out
    }
}

impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&"* -> ".repeat(self.0 as usize))?;
        f.write_str("*")
    }
}

/// A class of the core library the compiler knows. `Eq` and `Ord` it writes instances of: for
/// records, tuples and `()` whenever all their parts have one (structural instances), and for a
/// custom type, which has `Eq` whenever it can and derives `Ord`. `Num` types whole literals
/// and negation. They are `Basics`' classes. `Codec`'s `Encode` and `Decode` it writes as `Ord`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum CoreClass {
    /// `Eq`.
    Eq,
    /// `Ord`.
    Ord,
    /// `Num`: a whole literal's and negation's class.
    Num,
    /// `Encode`.
    Encode,
    /// `Decode`.
    Decode,
}

impl CoreClass {
    /// Every core class.
    pub const ALL: [CoreClass; 5] = [
        CoreClass::Eq,
        CoreClass::Ord,
        CoreClass::Num,
        CoreClass::Encode,
        CoreClass::Decode,
    ];

    /// Its name.
    pub fn name(self) -> Symbol {
        match self {
            CoreClass::Eq => Symbol::EQ,
            CoreClass::Ord => Symbol::ORD,
            CoreClass::Num => Symbol::NUM,
            CoreClass::Encode => Symbol::ENCODE,
            CoreClass::Decode => Symbol::DECODE,
        }
    }

    /// Whether records, tuples and `()` have its instances, and custom types derive it.
    pub fn structural(self) -> bool {
        self != CoreClass::Num
    }

    /// The core class named `name` in `module`, if it is one.
    pub fn of(module: ModuleName, name: Symbol) -> Option<CoreClass> {
        if (module.author, module.project) != (Symbol::ELM, Symbol::CORE) {
            return None;
        }
        let class = CoreClass::ALL.into_iter().find(|c| c.name() == name)?;
        let home = match class {
            CoreClass::Encode | CoreClass::Decode => Symbol::CODEC,
            CoreClass::Eq | CoreClass::Ord | CoreClass::Num => Symbol::BASICS,
        };
        (module.module == home).then_some(class)
    }
}

/// A node of the hash-consed type table.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum TypeNode {
    /// A type variable: an identity unique within the table.
    Var {
        /// The identity.
        id: u32,
        /// The written name, for annotated (rigid) variables.
        name: Option<Symbol>,
        /// Whether it is a number's, in the types of an error: it is shown as `number`.
        number: bool,
    },
    /// A type constructor applied to arguments, possibly fewer than it takes (a partial
    /// application, `Result e`, of kind `* -> *`).
    App(TyCon, Vec<TypeId>),
    /// A type variable applied to arguments (`f a`): the variable, and one argument or more.
    /// Never headed by anything but a variable: [`TypeTable::apply`] builds it.
    VarApp(TypeId, Box<[TypeId]>),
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
    /// A type variable: its identity within the table and written name.
    Var {
        /// The identity.
        id: u32,
        /// The written name, for annotated (rigid) variables.
        name: Option<Symbol>,
        /// Whether it is a number's, in the types of an error.
        number: bool,
    },
    /// A type constructor applied to arguments, possibly fewer than it takes.
    App(TyCon, &'a [TypeId]),
    /// A type variable applied to arguments.
    VarApp(TypeId, &'a [TypeId]),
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

impl<'a> TypeView<'a> {
    /// The types this node points at: arguments, parts, field types and extension, an alias's
    /// arguments then its expansion.
    pub fn children(self) -> impl Iterator<Item = TypeId> + 'a {
        let (list, fields, more) = match self {
            TypeView::App(_, xs) | TypeView::Tuple(xs) => (xs, &[][..], [None, None]),
            TypeView::VarApp(f, xs) => (xs, &[][..], [Some(f), None]),
            TypeView::Fn(a, b) => (&[][..], &[][..], [Some(a), Some(b)]),
            TypeView::Record { fields, ext, .. } => (&[][..], fields, [ext, None]),
            TypeView::Alias { args, actual, .. } => (args, &[][..], [Some(actual), None]),
            TypeView::Var { .. } | TypeView::Unit | TypeView::Error => {
                (&[][..], &[][..], [None, None])
            }
        };
        list.iter().copied().chain(fields.iter().map(|&(_, f)| f)).chain(more.into_iter().flatten())
    }

    /// The node this view reads, owned (to build a modified copy).
    pub fn to_node(self) -> TypeNode {
        match self {
            TypeView::Var { id, name, number } => TypeNode::Var { id, name, number },
            TypeView::App(c, args) => TypeNode::App(c, args.to_vec()),
            TypeView::VarApp(f, args) => TypeNode::VarApp(f, args.into()),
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
                TypeView::Var { .. } | TypeView::VarApp(..) | TypeView::Error => (false, false),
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
    pub fn push_var(&mut self, id: u32, name: Option<Symbol>, number: bool) -> TypeId {
        assert!(!self.frozen, "pushing into a frozen type table");
        self.nodes.push(TypeNode::Var { id, name, number })
    }

    /// `head` applied to `args`, normalized: a constructor's application extended
    /// (`Result e` applied to `a` is `Result e a`), a variable's too, a variable applied, the
    /// poison type absorbing them. What substituting a type for an applied variable gives.
    /// Anything else (a function, a tuple, a record, `()`, an alias) takes no arguments: the
    /// poison type (kind checking rules it out).
    pub fn apply(&mut self, head: TypeId, args: &[TypeId]) -> TypeId {
        if args.is_empty() {
            return head;
        }
        let node = match self.view(head) {
            TypeView::App(c, pre) => TypeNode::App(c, [pre, args].concat()),
            TypeView::VarApp(f, pre) => TypeNode::VarApp(f, [pre, args].concat().into()),
            TypeView::Var { .. } => TypeNode::VarApp(head, args.into()),
            _ => TypeNode::Error,
        };
        self.intern(node)
    }

    /// The variables `t` mentions, each once, in order of first appearance.
    pub fn vars(&self, t: TypeId) -> Vec<TypeId> {
        let (mut out, mut seen, mut stack) = (Vec::new(), HashSet::default(), vec![t]);
        while let Some(x) = stack.pop() {
            if !seen.insert(x) {
                continue;
            }
            match self.view(x) {
                TypeView::Var { .. } => out.push(x),
                v => {
                    let first = stack.len();
                    stack.extend(v.children());
                    stack[first..].reverse();
                }
            }
        }
        out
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
            &TypeNode::Var { id, name, number } => TypeView::Var { id, name, number },
            TypeNode::App(c, args) => TypeView::App(*c, args),
            TypeNode::VarApp(f, args) => TypeView::VarApp(*f, args),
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
        VarApp(u32, Vec<u32>),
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
            TypeView::VarApp(f, args) => {
                Key::VarApp(of(f, &class), args.iter().map(|&a| of(a, &class)).collect())
            }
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

/// A type scheme `forall quant. context => ty`: its quantified variables, a range of its
/// owner's quantifier pool ([`TypedIr::quants`], [`Interface::quants`]), its context, a range
/// of its owner's predicate pool ([`TypedIr::preds`], [`Interface::preds`]), and the type,
/// which a definition's body has (an annotated one's skolems are frozen to its quantifiers). A
/// use instantiates the quantifiers and must satisfy the context at their instantiation (Jones,
/// *Qualified Types*, 1994).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Scheme {
    /// Quantified variables (`Var` nodes of the owner's table), in instantiation order.
    pub quant: Range<TypeId>,
    /// The predicates on the quantifiers.
    pub context: Range<Pred>,
    /// The type.
    pub ty: TypeId,
}

/// A predicate of a scheme's context: a class on one of its quantifiers, by position.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Pred {
    /// The class.
    pub class: GlobalRef,
    /// The quantifier's position in the scheme's (or the local's) quantifiers.
    pub var: u32,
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
        let a = t.push_var(1, None, false);
        let b = t.push_var(2, None, false);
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
