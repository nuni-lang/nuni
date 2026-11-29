//! Data definitions shared by sema, recheck and the future backend: the canonical HIR, the
//! hash-consed type table, schemes, the typed IR, and module interfaces.
//!
//! Everything here is plain data in flat arrays addressed by `u32` IDs (data-oriented
//! design; architecture: Data formats & layout). Variable-length children live in a shared
//! `extra` array as `(start, len)` ranges. This crate holds no algorithms beyond construction
//! and traversal: canonicalization lives in `nuni_canon`, inference in `nuni_types`,
//! verification in `nuni_recheck`.

use nuni_base::hash::FxHashMap as HashMap;
use std::sync::Arc;

use nuni_base::{IndexVec, ModuleId, Symbol, newtype_index};

pub mod builder;
pub mod elm_compat;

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

impl GlobalRef {
    /// The built-in `List` type (`elm/core:List.List`), which no module defines: Elm puts it
    /// into every module's unqualified type scope by itself (`Canonicalize/Environment/
    /// Foreign.hs:62-64`). A reserved module ID; its item is union 0.
    pub const LIST: GlobalRef = GlobalRef { module: ModuleId(u32::MAX), item: ItemRef(2 << 30) };
}

/// A literal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// A literal pattern's value: two are equal exactly when Elm's are (`Nitpick/PatternMatches.hs`
/// compares them for exhaustiveness).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PatLit {
    /// An `Int`: the 64-bit value Elm's parser computes (wrapping; `0x10` and `16` are equal).
    Int(i64),
    /// A `Char`: its text in the module's literal pool ([`Hir::literal`]).
    Char(u32),
    /// A `String`: its text in the module's literal pool ([`Hir::literal`]).
    Str(u32),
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
    /// `f a…`: the function, and the arguments (ExprIds in `extra`). A binary operator is a
    /// call whose function is a `Global` node spanning the operator token.
    Call {
        /// The function.
        func: ExprId,
        /// The arguments, as `ExprId`s in `extra`.
        args: Range,
    },
    /// A kernel value, `Elm.Kernel.Module.name` (module, name).
    Kernel(Symbol, Symbol),
    /// `-e`.
    Negate(ExprId),
    /// `[e, …]` (ExprIds in `extra`).
    List(Range),
    /// `if c then e else …`: (condition, branch) ExprId pairs in `extra`, then the final branch.
    If {
        /// Condition and branch pairs.
        branches: Range,
        /// The final `else`.
        otherwise: ExprId,
    },
    /// `let …  in body`: `LetDefId`s in `extra`, in dependency order (see [`LetDef::group_end`]).
    Let {
        /// The definitions.
        defs: Range,
        /// The body.
        body: ExprId,
    },
    /// `case e of …`: (PatId, ExprId) branch pairs in `extra`.
    Case {
        /// The scrutinee.
        scrutinee: ExprId,
        /// The branches.
        branches: Range,
    },
    /// `.field`.
    Accessor(Symbol),
    /// `e.field`.
    Access {
        /// The record.
        record: ExprId,
        /// The field.
        field: Symbol,
    },
    /// `{ r | f = e, … }`: (field Symbol, ExprId) pairs in `extra`.
    Update {
        /// The record (a variable).
        record: ExprId,
        /// The updated fields.
        fields: Range,
    },
    /// `{ f = e, … }`: (field Symbol, ExprId) pairs in `extra`, in source order.
    Record(Range),
    /// `(a, b)` or `(a, b, c)` (ExprIds in `extra`).
    Tuple(Range),
    /// An expression that failed to canonicalize; its type is the poison type.
    Error,
}

const _: () = assert!(size_of::<ExprKind>() <= 16);

newtype_index!(
    /// A `let` definition in a module's HIR.
    pub struct LetDefId;
);

/// A `let` definition: a function or value binding one local, or a destructuring.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LetDef {
    /// The bound local, or `None` for a destructuring (`pattern = e`).
    pub local: Option<LocalId>,
    /// A destructuring's pattern (`None` for a function or value definition).
    pub pattern: Option<PatId>,
    /// Parameters, as `PatId`s in `extra`.
    pub params: Range,
    /// The body.
    pub body: ExprId,
    /// The annotation, if any.
    pub annotation: Option<AnnId>,
    /// Whether this definition ends its group of mutually dependent definitions.
    pub group_end: bool,
}

/// A pattern.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatKind {
    /// Binds a local.
    Var(LocalId),
    /// `_`.
    Anything,
    /// An `Int`, `Char` or `String` literal.
    Literal(PatLit),
    /// A constructor with argument patterns: an index into [`Hir::heads`], PatIds in `extra`.
    Ctor {
        /// The constructor, in [`Hir::heads`].
        head: u32,
        /// Argument patterns.
        args: Range,
    },
    /// `{ a, b }`: the bound locals, `LocalId`s in `extra` (each local's name is its field).
    Record(Range),
    /// `(a, b)` or `(a, b, c)` (PatIds in `extra`).
    Tuple(Range),
    /// `[p, …]` (PatIds in `extra`).
    List(Range),
    /// `p :: q`.
    Cons(PatId, PatId),
    /// `p as x`.
    Alias(PatId, LocalId),
    /// `()`.
    Unit,
    /// A pattern that failed to canonicalize.
    Error,
}

const _: () = assert!(size_of::<PatKind>() <= 16);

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

/// A type-annotation node, as written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnnKind {
    /// A type variable, by name.
    Var(Symbol),
    /// A union or alias applied to arguments: an index into [`Hir::heads`], AnnIds in `extra`.
    App {
        /// The type, in [`Hir::heads`].
        head: u32,
        /// Arguments.
        args: Range,
    },
    /// `a -> b`.
    Arrow(AnnId, AnnId),
    /// `()`.
    Unit,
    /// `(a, b)` or `(a, b, c)` (AnnIds in `extra`).
    Tuple(Range),
    /// `{ r | f : t, … }`: (field Symbol, AnnId) pairs in `extra`; `ext` is the extension
    /// variable's symbol, or `u32::MAX` for none.
    Record {
        /// Fields.
        fields: Range,
        /// The extension variable.
        ext: u32,
    },
    /// An annotation that failed to canonicalize.
    Error,
}

const _: () = assert!(size_of::<AnnKind>() <= 16);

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

/// A union type declaration.
#[derive(Clone, Debug)]
pub struct UnionDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: (u32, u32),
    /// Type parameters.
    pub params: Vec<Symbol>,
    /// Constructors, in order. Constructor `k` of the module overall (unions in source order)
    /// is `ItemRef(Ctor, k)`.
    pub ctors: Vec<CtorDecl>,
    /// What importers see.
    pub visibility: Visibility,
}

/// One constructor of a union.
#[derive(Clone, Debug)]
pub struct CtorDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: (u32, u32),
    /// Argument types (AnnIds in `extra`).
    pub args: Range,
}

/// A type alias declaration.
#[derive(Clone, Debug)]
pub struct AliasDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: (u32, u32),
    /// Type parameters.
    pub params: Vec<Symbol>,
    /// The aliased type.
    pub body: AnnId,
    /// For an alias of a closed record, its fields in declaration order: the arguments of
    /// its constructor.
    pub record_fields: Option<Vec<Symbol>>,
    /// Whether importers see it.
    pub exposed: bool,
}

/// What a value that is not a definition is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OtherValueKind {
    /// A `port`.
    Port,
    /// An effect manager's generated `command` or `subscription`.
    Effect,
}

/// A top-level value that is not a definition: value `defs.len() + k` of the module is the
/// `k`th of these.
#[derive(Clone, Debug)]
pub struct OtherValue {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: (u32, u32),
    /// What it is.
    pub kind: OtherValueKind,
    /// A port's type.
    pub annotation: Option<AnnId>,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// An `infix` declaration (kernel packages only).
#[derive(Clone, Debug)]
pub struct BinopDecl {
    /// The operator.
    pub name: Symbol,
    /// The function it stands for, by name.
    pub func: Symbol,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: u8,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// The symbol of a name the source does not give one (a nameless declaration, `(..)`): never
/// in the interner.
pub const NO_NAME: Symbol = Symbol::from_raw(u32::MAX);

/// A module's canonical HIR.
#[derive(Clone, Debug, Default)]
pub struct Hir {
    /// The module.
    pub module: ModuleId,
    /// Top-level definitions in source order.
    pub defs: IndexVec<DefIndex, Def>,
    /// Groups of mutually dependent definitions, dependencies first (Tarjan), as CSR: the
    /// members of group `i` are `scc_members[scc_bounds[i]..scc_bounds[i + 1]]`.
    pub scc_members: Vec<DefIndex>,
    /// Group boundaries into `scc_members`, starting with 0.
    pub scc_bounds: Vec<u32>,
    /// Per group, whether it is recursive: two or more definitions, or one that refers to
    /// itself (Elm's `DeclareRec`).
    pub scc_recursive: Vec<bool>,
    /// The heads of constructor patterns and type applications, referenced by index.
    pub heads: Vec<GlobalRef>,
    /// Union types, in source order.
    pub unions: Vec<UnionDecl>,
    /// Type aliases, in source order.
    pub aliases: Vec<AliasDecl>,
    /// Ports, then effect-manager functions.
    pub other_values: Vec<OtherValue>,
    /// An effect module's `command` union (`MyCmd`), an index into `unions`: the generated
    /// `command : MyCmd msg -> Cmd msg` is typed from it (M4).
    pub effect_cmd: Option<u32>,
    /// An effect module's `subscription` union (`MySub`), an index into `unions`.
    pub effect_sub: Option<u32>,
    /// `infix` declarations.
    pub binops: Vec<BinopDecl>,
    /// `let` definitions.
    pub let_defs: IndexVec<LetDefId, LetDef>,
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
    /// The pool of `Char` and `String` pattern literals: each distinct (kind, text) once, in
    /// first-occurrence order, its text exactly the `ES.String` Elm's parser builds
    /// (`Parse/String.hs`: escapes kept as written, `\u{…}` as `\uXXXX`, `'` in a string and
    /// `"` in a char escaped, a raw newline or CR in `"""` escaped). Entry `i` is
    /// `literal_bytes[literal_ends[i - 1]..literal_ends[i]]`.
    pub literal_bytes: Vec<u8>,
    /// Where each pool entry ends in `literal_bytes`.
    pub literal_ends: Vec<u32>,
}

impl Hir {
    /// The groups of mutually dependent definitions, dependencies first.
    pub fn sccs(&self) -> impl Iterator<Item = &[DefIndex]> {
        self.scc_bounds.windows(2).map(|w| &self.scc_members[w[0] as usize..w[1] as usize])
    }

    /// Replaces the groups (each a list of definitions, dependencies first, and whether it is
    /// recursive).
    pub fn set_sccs(
        &mut self,
        groups: impl IntoIterator<Item = (impl IntoIterator<Item = DefIndex>, bool)>,
    ) {
        self.scc_members.clear();
        self.scc_bounds = vec![0];
        self.scc_recursive.clear();
        for (g, recursive) in groups {
            self.scc_members.extend(g);
            self.scc_bounds.push(self.scc_members.len() as u32);
            self.scc_recursive.push(recursive);
        }
    }

    /// Each of the module's constructors, `ItemRef(Ctor, k)` at index `k` (unions in source
    /// order, then their constructors), as (union, tag).
    pub fn ctor_slots(&self) -> Vec<(u32, u32)> {
        let slots = self.unions.iter().enumerate();
        slots.flat_map(|(u, d)| (0..d.ctors.len() as u32).map(move |t| (u as u32, t))).collect()
    }

    /// Whether `d` is in a recursive group.
    pub fn recursive(&self, d: DefIndex) -> bool {
        self.sccs().zip(&self.scc_recursive).any(|(g, &r)| r && g.contains(&d))
    }

    /// A `let`'s definitions (its `defs`, as `LetDefId`s) split into groups of mutually
    /// dependent definitions, in dependency order: each group ends at a definition marked
    /// [`LetDef::group_end`].
    pub fn let_groups(&self, defs: Range) -> impl Iterator<Item = &[u32]> {
        self.extra(defs).split_inclusive(|&d| self.let_defs[LetDefId(d)].group_end)
    }

    /// The text of pool entry `id` (a [`PatLit::Char`] or [`PatLit::Str`]).
    pub fn literal(&self, id: u32) -> &[u8] {
        let i = id as usize;
        let start = if i == 0 { 0 } else { self.literal_ends[i - 1] as usize };
        &self.literal_bytes[start..self.literal_ends[i] as usize]
    }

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
    pub quant: Range,
    /// The type.
    pub ty: TypeId,
}

/// The quantifiers of `s` in `pool`.
fn quantifiers_in(pool: &[TypeId], s: Scheme) -> &[TypeId] {
    &pool[s.quant.as_usize()]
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
    /// Each of [`Hir::other_values`]' schemes: a port's from its annotation, an effect
    /// manager's `command : MyCmd msg -> Cmd msg` / `subscription : MySub msg -> Sub msg`.
    pub other_scheme: Vec<Scheme>,
    /// The quantifier pool every scheme and `local_quant` range points into.
    pub quants: Vec<TypeId>,
    /// The type of every local binder (lambda and `let` definitions, pattern variables).
    pub local_type: IndexVec<LocalId, TypeId>,
    /// The quantifiers of a generalized local (a `let` definition, or a local a destructuring
    /// `let` binds), a range of `quants`; empty when the binder is monomorphic.
    pub local_quant: IndexVec<LocalId, Range>,
    /// `(ExprId, start, len)` into `inst_args`, sorted by `ExprId`: the instantiation of every
    /// use of a generalized definition, in the order of its scheme's quantifiers.
    pub inst: Vec<(ExprId, u32, u32)>,
    /// Instantiation arguments.
    pub inst_args: Vec<TypeId>,
}

impl TypedIr {
    /// The quantifiers of `s`, a scheme of this typed IR.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }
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

/// A module's canonical name: its package and dotted module name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ModuleName {
    /// Package author.
    pub author: Symbol,
    /// Package project.
    pub project: Symbol,
    /// The dotted module name.
    pub module: Symbol,
}

/// A union constructor.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ICtor {
    /// The constructor's name.
    pub name: Symbol,
    /// Its union, an index into [`Interface::unions`].
    pub union: u32,
    /// Its position among the union's constructors.
    pub tag: u32,
    /// Argument types, in the interface's table (over the union's parameters).
    pub args: Vec<TypeId>,
}

/// How much of a union importers see.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visibility {
    /// `Type(..)`: the type and its constructors.
    Open,
    /// `Type`: the type only.
    Closed,
    /// Not exposed.
    Private,
}

/// A union type.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IUnion {
    /// The name.
    pub name: Symbol,
    /// Type parameters, by name.
    pub params: Vec<Symbol>,
    /// Its constructors, indices into [`Interface::ctors`].
    pub ctors: Vec<u32>,
    /// What importers see.
    pub visibility: Visibility,
}

/// A type alias.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IAlias {
    /// The name.
    pub name: Symbol,
    /// Type parameters, by name.
    pub params: Vec<Symbol>,
    /// The body, in the interface's table (over the parameters).
    pub body: TypeId,
    /// For a record alias, its fields in declaration order: the argument order of its
    /// constructor (`Point 1 2`).
    pub record_fields: Option<Vec<Symbol>>,
    /// Whether importers see it.
    pub exposed: bool,
}

/// Operator associativity.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Assoc {
    /// `infix left`.
    Left,
    /// `infix non`.
    Non,
    /// `infix right`.
    Right,
}

/// An operator: its function (a value of the same module), associativity and precedence.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IBinop {
    /// The operator, such as `+`.
    pub name: Symbol,
    /// The function it stands for, an index into [`Interface::values`].
    pub func: u32,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: u8,
}

/// A module's interface: what importers see. Immutable once published.
#[derive(Clone, Debug)]
pub struct Interface {
    /// The module.
    pub module: ModuleId,
    /// Its canonical name.
    pub canonical: ModuleName,
    /// Values in the home module's definition order (indexed by `ItemRef` value indices).
    pub values: Vec<IValue>,
    /// Constructors, by union then tag.
    pub ctors: Vec<ICtor>,
    /// Union types.
    pub unions: Vec<IUnion>,
    /// Aliases.
    pub aliases: Vec<IAlias>,
    /// Operators, sorted by name.
    pub binops: Vec<IBinop>,
    /// Importable names → items, sorted by (name, kind): values, constructors of open unions
    /// and record-alias constructors (`ItemRef(Alias, i)`) in the constructor namespace, exposed
    /// unions and aliases in the type namespace.
    pub by_name: Vec<(Symbol, ItemRef)>,
    /// The types the interface mentions.
    pub types: Arc<TypeTable>,
    /// The quantifier pool its values' schemes point into.
    pub quants: Vec<TypeId>,
}

impl Interface {
    /// The quantifiers of `s`, a scheme of this interface.
    pub fn quantifiers(&self, s: Scheme) -> &[TypeId] {
        quantifiers_in(&self.quants, s)
    }
}

/// The most type nodes [`display_type`] prints; a larger expansion of a shared type ends in
/// `…` (a type that is small as a DAG can be exponential as a tree).
pub const DISPLAY_NODE_LIMIT: usize = 100_000;

/// Prints a type in Elm's style: arrows right-associative, a function argument parenthesized,
/// annotation variables under their written names, other variables named `a`, `b`, … in order
/// of first appearance, and constrained ones `number`, `number1`, … (as `elm repl` does).
pub fn display_type(table: &TypeTable, ty: TypeId, interner: &nuni_base::Interner) -> String {
    display_type_within(table, ty, interner, DISPLAY_NODE_LIMIT, usize::MAX)
}

/// [`display_type`], printing at most `limit` type nodes and about `max_bytes` bytes (a name
/// is cut on a character boundary), then `…`: the work and the text do not grow with the
/// type's size or its names' lengths.
pub fn display_type_within(
    table: &TypeTable,
    ty: TypeId,
    interner: &nuni_base::Interner,
    limit: usize,
    max_bytes: usize,
) -> String {
    struct Names<'a> {
        interner: &'a nuni_base::Interner,
        given: HashMap<u32, String>,
        limit: usize,
        max_bytes: usize,
        nodes: usize,
        plain: usize,
        classed: HashMap<Class, usize>,
    }
    impl Names<'_> {
        /// Whether the node or byte limit is reached: a list of parts stops there (after the
        /// `…`).
        fn spent(&self, out: &str) -> bool {
            self.nodes > self.limit || out.len() >= self.max_bytes
        }

        /// Writes `name`, cut to the bytes left (on a character boundary, then `…`).
        fn put(&self, out: &mut String, name: &str) {
            let left = self.max_bytes.saturating_sub(out.len());
            if name.len() <= left {
                out.push_str(name);
            } else {
                let mut cut = left;
                while !name.is_char_boundary(cut) {
                    cut -= 1;
                }
                out.push_str(&name[..cut]);
                out.push('…');
            }
        }

        fn of(&mut self, id: u32, class: Option<Class>, name: Option<Symbol>) -> String {
            if let Some(n) = self.given.get(&id) {
                return n.clone();
            }
            let n = match (name, class) {
                (Some(s), _) => {
                    // Copied at most `max_bytes` of (a written name can be any length).
                    let name = self.interner.resolve(s);
                    let mut cut = name.len().min(self.max_bytes);
                    while !name.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    name[..cut].to_owned()
                }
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
    /// `Name arg …`, an argument parenthesized unless it is atomic.
    fn applied(
        t: &TypeTable,
        c: &TyCon,
        args: &[TypeId],
        names: &mut Names<'_>,
        out: &mut String,
        depth: u32,
    ) {
        names.put(out, names.interner.resolve(c.name));
        for a in args {
            out.push(' ');
            let atomic = match t.view(*a) {
                TypeView::Var { .. }
                | TypeView::Unit
                | TypeView::Tuple(_)
                | TypeView::Record { .. } => true,
                TypeView::App(_, xs) => xs.is_empty(),
                TypeView::Alias { args, .. } => args.is_empty(),
                _ => false,
            };
            if !atomic {
                out.push('(');
            }
            go(t, *a, names, out, depth + 1);
            if !atomic {
                out.push(')');
            }
        }
    }
    fn go(t: &TypeTable, ty: TypeId, names: &mut Names<'_>, out: &mut String, depth: u32) {
        names.nodes += 1;
        if depth > 10_000 || names.spent(out) {
            if !out.ends_with('…') {
                out.push('…');
            }
            return;
        }
        match t.view(ty) {
            TypeView::Var { id, class, name } => {
                let n = names.of(id, class, name);
                names.put(out, &n);
            }
            TypeView::App(c, args) => applied(t, &c, args, names, out, depth),
            TypeView::Alias { con, args, .. } => applied(t, &con, args, names, out, depth),
            TypeView::Fn(a, b) => {
                let wrap = matches!(t.view(a), TypeView::Fn(..));
                if wrap {
                    out.push('(');
                }
                go(t, a, names, out, depth + 1);
                if wrap {
                    out.push(')');
                }
                out.push_str(" -> ");
                go(t, b, names, out, depth + 1);
            }
            TypeView::Unit => out.push_str("()"),
            TypeView::Tuple(xs) => {
                out.push_str("( ");
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    go(t, *x, names, out, depth + 1);
                    if names.spent(out) {
                        break;
                    }
                }
                out.push_str(" )");
            }
            TypeView::Record { fields, ext, .. } => {
                if fields.is_empty() && ext.is_none() {
                    out.push_str("{}");
                } else {
                    out.push_str("{ ");
                    if let Some(e) = ext {
                        go(t, e, names, out, depth + 1);
                        out.push_str(" | ");
                    }
                    // Fields by name (I12: never by symbol order).
                    let mut fs: Vec<&(Symbol, TypeId)> = fields.iter().collect();
                    fs.sort_by(|a, b| names.interner.resolve(a.0).cmp(names.interner.resolve(b.0)));
                    for (i, (f, ft)) in fs.into_iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        names.put(out, names.interner.resolve(*f));
                        out.push_str(" : ");
                        go(t, *ft, names, out, depth + 1);
                        if names.spent(out) {
                            break;
                        }
                    }
                    out.push_str(" }");
                }
            }
            TypeView::Error => out.push('?'),
        }
    }
    let mut names = Names {
        interner,
        given: HashMap::default(),
        limit,
        max_bytes,
        nodes: 0,
        plain: 0,
        classed: HashMap::default(),
    };
    let mut out = String::new();
    go(table, ty, &mut names, &mut out, 0);
    out
}

/// One import of a module, in the driver's order: the default imports, then the written ones
/// in source order.
#[derive(Clone, Copy, Debug)]
pub struct Import<'a> {
    /// The imported module.
    pub module: ModuleId,
    /// Its interface; `None` for a kernel module (`Elm.Kernel.X`), which brings no names.
    pub interface: Option<&'a Interface>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bounded_display_cuts_names_on_character_boundaries() {
        let mut interner = nuni_base::Interner::new();
        let mut t = TypeTable::default();
        let wide = interner.intern(&"é".repeat(1_000));
        let con = TyCon { name: wide, ..TyCon::INT };
        let ty = t.intern(TypeNode::App(con, Vec::new()));
        for max in [0, 1, 2, 3, 41] {
            let shown = display_type_within(&t, ty, &interner, 60, max);
            assert!(shown.len() <= max + '…'.len_utf8(), "{max}: {} bytes", shown.len());
            assert!(shown.ends_with('…'), "{shown}");
        }
        assert_eq!(display_type(&t, ty, &interner), "é".repeat(1_000));
    }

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
