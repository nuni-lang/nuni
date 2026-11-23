//! Data definitions shared by sema, recheck and the future backend: the canonical HIR, the
//! hash-consed type table, schemes, the typed IR, and module interfaces.
//!
//! Everything here is plain data in flat arrays addressed by `u32` IDs (data-oriented
//! design; architecture: Data formats & layout). Variable-length children live in a shared
//! `extra` array as `(start, len)` ranges. This crate holds no algorithms beyond construction
//! and traversal: inference lives in `nuni_sema`, verification in `nuni_recheck`.

use nuni_base::hash::FxHashMap as HashMap;
use std::sync::Arc;

use nuni_base::{IndexVec, ModuleId, Symbol, newtype_index};

newtype_index!(
    /// An expression in a module's HIR.
    pub struct ExprId;
);
newtype_index!(
    /// A pattern in a module's HIR.
    pub struct PatId;
);
newtype_index!(
    /// A type annotation node in a module's HIR.
    pub struct AnnId;
);
newtype_index!(
    /// A local variable (a parameter or lambda binder), per module.
    pub struct LocalId;
);
newtype_index!(
    /// A top-level definition, per module, in source order.
    pub struct DefIndex;
);
newtype_index!(
    /// A type in a [`TypeTable`].
    pub struct TypeId;
);

/// A `(start, len)` range into an `extra` array.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Range {
    /// First element.
    pub start: u32,
    /// Number of elements.
    pub len: u32,
}

impl Range {
    /// The range as a `usize` range.
    pub fn as_usize(self) -> std::ops::Range<usize> {
        self.start as usize..(self.start + self.len) as usize
    }
}

/// The kind of an item an [`ItemRef`] points at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ItemKind {
    /// A value (top-level definition).
    Value,
    /// A union constructor.
    Ctor,
    /// A union type.
    Union,
    /// A type alias.
    Alias,
}

/// A reference to an item of a module's [`Interface`]: the kind in the top 2 bits, the index
/// into the matching interface vector below them. The index is the same in the home module
/// and in importers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemRef(u32);

impl ItemRef {
    /// Builds a reference. Panics if `index` needs more than 30 bits.
    pub fn new(kind: ItemKind, index: u32) -> Self {
        assert!(index < 1 << 30, "item index overflow");
        let k = match kind {
            ItemKind::Value => 0,
            ItemKind::Ctor => 1,
            ItemKind::Union => 2,
            ItemKind::Alias => 3,
        };
        ItemRef((k << 30) | index)
    }

    /// The kind.
    pub fn kind(self) -> ItemKind {
        match self.0 >> 30 {
            0 => ItemKind::Value,
            1 => ItemKind::Ctor,
            2 => ItemKind::Union,
            _ => ItemKind::Alias,
        }
    }

    /// The index into the interface vector for [`ItemRef::kind`].
    pub fn index(self) -> u32 {
        self.0 & ((1 << 30) - 1)
    }
}

/// A reference to an item of some module.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GlobalRef {
    /// The defining module.
    pub module: ModuleId,
    /// The item.
    pub item: ItemRef,
}

/// A literal.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Literal {
    /// An integer literal: type `number`.
    Int,
    /// A float literal: type `Float`.
    Float,
    /// A string literal: type `String`.
    String,
    /// A char literal: type `Char`.
    Char,
    /// `()`.
    Unit,
}

/// An expression. At most 16 bytes; children live in `extra`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ExprKind {
    /// A literal.
    Literal(Literal),
    /// A local variable.
    Local(LocalId),
    /// A top-level value of some module.
    Global(GlobalRef),
    /// `\p… -> body`: parameters (PatIds in `extra`), body.
    Lambda {
        /// Parameter patterns, as `PatId`s in `extra`.
        params: Range,
        /// The body.
        body: ExprId,
    },
    /// `f a…`: the function, and the arguments (ExprIds in `extra`).
    Call {
        /// The function.
        func: ExprId,
        /// The arguments, as `ExprId`s in `extra`.
        args: Range,
    },
    /// An expression that failed to canonicalize; its type is the poison type.
    Error,
}

const _: () = assert!(size_of::<ExprKind>() <= 16);

/// A pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatKind {
    /// Binds a local.
    Var(LocalId),
    /// `_`.
    Anything,
    /// A pattern that failed to canonicalize.
    Error,
}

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

/// A type-annotation node, as written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnnKind {
    /// A type variable, by name.
    Var(Symbol),
    /// A named type with no arguments (the M1 subset).
    Con(TyCon),
    /// `a -> b`.
    Arrow(AnnId, AnnId),
    /// `()`.
    Unit,
    /// An annotation that failed to canonicalize.
    Error,
}

/// A top-level definition.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Def {
    /// The defined name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: (u32, u32),
    /// Parameters, as `PatId`s in the HIR's `extra`.
    pub params: Range,
    /// The body.
    pub body: ExprId,
    /// The annotation, if any.
    pub annotation: Option<AnnId>,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// A module's canonical HIR.
#[derive(Clone, Debug, Default)]
pub struct Hir {
    /// The module.
    pub module: ModuleId,
    /// Top-level definitions in source order.
    pub defs: IndexVec<DefIndex, Def>,
    /// Groups of mutually dependent definitions, dependencies first (Tarjan).
    pub sccs: Vec<Vec<DefIndex>>,
    /// Expressions.
    pub exprs: IndexVec<ExprId, ExprKind>,
    /// Byte range of each expression.
    pub expr_span: IndexVec<ExprId, (u32, u32)>,
    /// Patterns.
    pub pats: IndexVec<PatId, PatKind>,
    /// Byte range of each pattern.
    pub pat_span: IndexVec<PatId, (u32, u32)>,
    /// Annotation nodes.
    pub anns: IndexVec<AnnId, AnnKind>,
    /// Byte range of each annotation node.
    pub ann_span: IndexVec<AnnId, (u32, u32)>,
    /// Locals: name and binder span.
    pub locals: IndexVec<LocalId, (Symbol, (u32, u32))>,
    /// Variable-length children.
    pub extra: Vec<u32>,
}

impl Hir {
    /// The `extra` elements of a range.
    pub fn extra(&self, r: Range) -> &[u32] {
        &self.extra[r.as_usize()]
    }

    /// Appends `items` to `extra`, returning their range.
    pub fn push_extra(&mut self, items: impl IntoIterator<Item = u32>) -> Range {
        let start = self.extra.len() as u32;
        self.extra.extend(items);
        Range { start, len: self.extra.len() as u32 - start }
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
    /// A type constructor applied to arguments.
    Con(TyCon, Vec<TypeId>),
    /// `a -> b`.
    Fn(TypeId, TypeId),
    /// `()`.
    Unit,
    /// The poison type of erroneous parts; unifies with anything.
    Error,
}

/// A hash-consed type table: equal types have equal [`TypeId`]s.
///
/// A module's table is built by [`TypeTable::intern`]. An interface's table is *frozen*
/// ([`TypeTable::frozen`]): its nodes are copied from a hash-consed table, so they are already
/// distinct, it keeps no dedup map, and it is never interned into.
#[derive(Clone, Debug, Default)]
pub struct TypeTable {
    nodes: IndexVec<TypeId, TypeNode>,
    dedup: HashMap<TypeNode, TypeId>,
    frozen: bool,
}

impl TypeTable {
    /// A frozen table of `nodes`, which must be pairwise distinct (as a subset copied from a
    /// hash-consed table is), so that equal types still have equal IDs.
    pub fn frozen(nodes: Vec<TypeNode>) -> TypeTable {
        TypeTable { nodes: nodes.into_iter().collect(), dedup: HashMap::default(), frozen: true }
    }

    /// Interns a node. Panics on a frozen table (an internal invariant: interfaces are never
    /// extended).
    pub fn intern(&mut self, node: TypeNode) -> TypeId {
        assert!(!self.frozen, "interning into a frozen type table");
        if let Some(&id) = self.dedup.get(&node) {
            return id;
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

    /// The node of `id`.
    pub fn get(&self, id: TypeId) -> &TypeNode {
        &self.nodes[id]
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

/// A type scheme: the quantified variables and the type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Scheme {
    /// Quantified variables, as `Var` nodes of the table.
    pub vars: Vec<TypeId>,
    /// The type.
    pub ty: TypeId,
}

/// The HIR with types: what sema produces and recheck verifies.
#[derive(Clone, Debug, Default)]
pub struct TypedIr {
    /// The canonical HIR.
    pub hir: Hir,
    /// Every type mentioned below.
    pub types: TypeTable,
    /// The type of each expression.
    pub expr_type: IndexVec<ExprId, TypeId>,
    /// The type of each pattern.
    pub pat_type: IndexVec<PatId, TypeId>,
    /// The scheme of each top-level definition.
    pub def_scheme: IndexVec<DefIndex, Scheme>,
    /// `(ExprId, start, len)` into `inst_args`, sorted by `ExprId`: the instantiation of every
    /// use of a generalized definition, in the order of its scheme's quantifiers.
    pub inst: Vec<(ExprId, u32, u32)>,
    /// Instantiation arguments.
    pub inst_args: Vec<TypeId>,
}

/// An exposed (or, for the home module, any) value of an interface.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IValue {
    /// The name.
    pub name: Symbol,
    /// The scheme, in the interface's own type table.
    pub scheme: Scheme,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// A module's interface: what importers see. Immutable once published.
#[derive(Clone, Debug)]
pub struct Interface {
    /// The module.
    pub module: ModuleId,
    /// Values in the home module's definition order (indexed by `ItemRef` value indices).
    pub values: Vec<IValue>,
    /// Names → items, sorted by name for canonicalization.
    pub by_name: Vec<(Symbol, ItemRef)>,
    /// The types the interface mentions.
    pub types: Arc<TypeTable>,
}

/// The most type nodes [`display_type`] prints; a larger expansion of a shared type ends in
/// `…` (a type that is small as a DAG can be exponential as a tree).
pub const DISPLAY_NODE_LIMIT: usize = 100_000;

/// Prints a type in Elm's style: arrows right-associative, a function argument parenthesized,
/// annotation variables under their written names, other variables named `a`, `b`, … in order
/// of first appearance, and constrained ones `number`, `number1`, … (as `elm repl` does).
pub fn display_type(table: &TypeTable, ty: TypeId, interner: &nuni_base::Interner) -> String {
    struct Names<'a> {
        interner: &'a nuni_base::Interner,
        given: HashMap<u32, String>,
        nodes: usize,
        plain: usize,
        classed: HashMap<Class, usize>,
    }
    impl Names<'_> {
        fn of(&mut self, id: u32, class: Option<Class>, name: Option<Symbol>) -> String {
            if let Some(n) = self.given.get(&id) {
                return n.clone();
            }
            let n = match (name, class) {
                (Some(s), _) => self.interner.resolve(s).to_owned(),
                (None, Some(c)) => {
                    let k = self.classed.entry(c).or_insert(0);
                    let n =
                        if *k == 0 { c.name().to_owned() } else { format!("{}{}", c.name(), k) };
                    *k += 1;
                    n
                }
                (None, None) => {
                    let k = self.plain;
                    self.plain += 1;
                    let letter = (b'a' + (k % 26) as u8) as char;
                    if k < 26 { letter.to_string() } else { format!("{letter}{}", k / 26) }
                }
            };
            self.given.insert(id, n.clone());
            n
        }
    }
    fn go(t: &TypeTable, ty: TypeId, names: &mut Names<'_>, out: &mut String, depth: u32) {
        names.nodes += 1;
        if depth > 10_000 || names.nodes > DISPLAY_NODE_LIMIT {
            if !out.ends_with('…') {
                out.push('…');
            }
            return;
        }
        match t.get(ty) {
            TypeNode::Var { id, class, name } => {
                let n = names.of(*id, *class, *name);
                out.push_str(&n);
            }
            TypeNode::Con(c, args) => {
                out.push_str(names.interner.resolve(c.name));
                for a in args {
                    out.push(' ');
                    let wrap = !matches!(t.get(*a), TypeNode::Var { .. } | TypeNode::Unit)
                        && !matches!(t.get(*a), TypeNode::Con(_, xs) if xs.is_empty());
                    if wrap {
                        out.push('(');
                    }
                    go(t, *a, names, out, depth + 1);
                    if wrap {
                        out.push(')');
                    }
                }
            }
            TypeNode::Fn(a, b) => {
                let wrap = matches!(t.get(*a), TypeNode::Fn(..));
                if wrap {
                    out.push('(');
                }
                go(t, *a, names, out, depth + 1);
                if wrap {
                    out.push(')');
                }
                out.push_str(" -> ");
                go(t, *b, names, out, depth + 1);
            }
            TypeNode::Unit => out.push_str("()"),
            TypeNode::Error => out.push('?'),
        }
    }
    let mut names = Names {
        interner,
        given: HashMap::default(),
        nodes: 0,
        plain: 0,
        classed: HashMap::default(),
    };
    let mut out = String::new();
    go(table, ty, &mut names, &mut out, 0);
    out
}
