//! The canonical HIR: expressions, patterns and annotations as flat arrays of kinds with
//! their spans, children as ranges of the shared `extra` array, and the module's declarations.

use nuni_base::{ByteRange, IndexVec, ModuleId, Packed, Range, Symbol, Texts};

use crate::*;

macro_rules! packed_ids {
    ($($id:ident),*) => {$(
        impl Packed for $id {
            fn unpack(raw: u32) -> Self {
                $id(raw)
            }
        }
    )*};
}
packed_ids!(ExprId, PatId, AnnId, LocalId, LetDefId);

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
    /// A class.
    Class,
    /// A class's method: a value of the class's module.
    Method,
}

/// A reference to an item of a module's [`Interface`]: the kind in the top 3 bits, the index
/// into the matching interface vector below them. The index is the same in the home module
/// and in importers.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ItemRef(u32);

impl ItemRef {
    /// The bits of the kind.
    const KIND_BITS: u32 = 3;
    /// The bits of the index.
    const INDEX_BITS: u32 = 32 - Self::KIND_BITS;
    /// The kinds, by code: in declaration order, so `KINDS[kind as usize]` is `kind`.
    const KINDS: [ItemKind; 6] = [
        ItemKind::Value,
        ItemKind::Ctor,
        ItemKind::Union,
        ItemKind::Alias,
        ItemKind::Class,
        ItemKind::Method,
    ];

    /// Builds a reference. Panics if `index` needs more than [`ItemRef::INDEX_BITS`] bits.
    pub fn new(kind: ItemKind, index: u32) -> Self {
        assert!(index < 1 << Self::INDEX_BITS, "item index overflow");
        ItemRef(((kind as u32) << Self::INDEX_BITS) | index)
    }

    /// The kind.
    pub fn kind(self) -> ItemKind {
        Self::KINDS[(self.0 >> Self::INDEX_BITS) as usize]
    }

    /// The index into the interface vector for [`ItemRef::kind`].
    pub fn index(self) -> u32 {
        self.0 & ((1 << Self::INDEX_BITS) - 1)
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
    pub const LIST: GlobalRef = GlobalRef { module: ModuleId(u32::MAX), item: ItemRef((ItemKind::Union as u32) << ItemRef::INDEX_BITS) };
}

/// An expression literal: its kind, which is all inference reads, and its value in the
/// module's expression-literal pool.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Literal {
    /// An integer literal: type `number`.
    Int(LitId),
    /// A float literal: type `Float`.
    Float(LitId),
    /// A string literal: type `String`.
    String(LitId),
    /// A char literal: type `Char`.
    Char(LitId),
    /// `()`.
    Unit,
}

const _: () = assert!(size_of::<Literal>() == 8);

/// A literal pattern's value: two are equal exactly when Elm's are (`Nitpick/PatternMatches.hs`
/// compares them for exhaustiveness).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PatLit {
    /// An `Int`: the 64-bit value Elm's parser computes (wrapping; `0x10` and `16` are equal).
    Int(i64),
    /// A `Char`: its text in the module's pattern-literal pool ([`Hir::pat_texts`]).
    Char(u32),
    /// A `String`: its text in the module's pattern-literal pool ([`Hir::pat_texts`]).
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
        params: Range<PatId>,
        /// The body.
        body: ExprId,
    },
    /// `f a…`: the function, and the arguments (ExprIds in `extra`). A binary operator is a
    /// call whose function is a `Global` node spanning the operator token.
    Call {
        /// The function.
        func: ExprId,
        /// The arguments, as `ExprId`s in `extra`.
        args: Range<ExprId>,
    },
    /// A kernel value, `Elm.Kernel.Module.name` (module, name).
    Kernel(Symbol, Symbol),
    /// `-e`.
    Negate(ExprId),
    /// `[e, …]` (ExprIds in `extra`).
    List(Range<ExprId>),
    /// `if c then e else …`: (condition, branch) ExprId pairs in `extra`, then the final branch.
    If {
        /// Condition and branch pairs.
        branches: Range<(ExprId, ExprId)>,
        /// The final `else`.
        otherwise: ExprId,
    },
    /// `let …  in body`: `LetDefId`s in `extra`, in dependency order (see [`LetDef::group_end`]).
    Let {
        /// The definitions.
        defs: Range<LetDefId>,
        /// The body.
        body: ExprId,
    },
    /// `case e of …`: (PatId, ExprId) branch pairs in `extra`.
    Case {
        /// The scrutinee.
        scrutinee: ExprId,
        /// The branches.
        branches: Range<(PatId, ExprId)>,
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
        fields: Range<(Symbol, ExprId)>,
    },
    /// `{ f = e, … }`: (field Symbol, ExprId) pairs in `extra`, in source order.
    Record(Range<(Symbol, ExprId)>),
    /// `(a, b)` or `(a, b, c)` (ExprIds in `extra`).
    Tuple(Range<ExprId>),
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
    pub params: Range<PatId>,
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
        args: Range<PatId>,
    },
    /// `{ a, b }`: the bound locals, `LocalId`s in `extra` (each local's name is its field).
    Record(Range<LocalId>),
    /// `(a, b)` or `(a, b, c)` (PatIds in `extra`).
    Tuple(Range<PatId>),
    /// `[p, …]` (PatIds in `extra`).
    List(Range<PatId>),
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

/// A type-annotation node, as written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnnKind {
    /// A type variable, by name.
    Var(Symbol),
    /// A union, primitive type or alias applied to arguments: an index into [`Hir::heads`],
    /// AnnIds in `extra`. An alias has all its arguments; a union or a primitive type, as an
    /// argument of another type, may have fewer (`T List`, a partial application).
    App {
        /// The type, in [`Hir::heads`].
        head: u32,
        /// Arguments.
        args: Range<AnnId>,
    },
    /// A type variable applied to arguments (`f a`): its name, AnnIds in `extra`.
    VarApp {
        /// The variable.
        var: Symbol,
        /// Arguments, one or more.
        args: Range<AnnId>,
    },
    /// `a -> b`.
    Arrow(AnnId, AnnId),
    /// `()`.
    Unit,
    /// `(a, b)` or `(a, b, c)` (AnnIds in `extra`).
    Tuple(Range<AnnId>),
    /// `{ r | f : t, … }`: (field Symbol, AnnId) pairs in `extra`; `ext` is the extension
    /// variable's symbol, or `u32::MAX` for none.
    Record {
        /// Fields.
        fields: Range<(Symbol, AnnId)>,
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
    pub name_span: ByteRange,
    /// Parameters, as `PatId`s in the HIR's `extra`.
    pub params: Range<PatId>,
    /// The body.
    pub body: ExprId,
    /// The annotation, if any.
    pub annotation: Option<AnnId>,
    /// Whether the module exposes it.
    pub exposed: bool,
    /// What it belongs to.
    pub owner: Owner,
}

/// What a top-level definition belongs to: only the module's own are named by the module's
/// names; a default method or an instance's method is reached through its class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    /// A definition of the module (or a primitive).
    Module,
    /// A method's default definition, in a class.
    Class,
    /// A method's definition in an instance.
    Instance,
}

/// A constraint of a context: a class on a type variable (`Eq a`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Constraint {
    /// The class.
    pub class: GlobalRef,
    /// The constrained variable.
    pub var: Symbol,
    /// Byte range of the constraint.
    pub span: ByteRange,
}

/// A class declaration.
#[derive(Clone, Debug)]
pub struct ClassDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: ByteRange,
    /// The class's type variable.
    pub var: Symbol,
    /// The superclasses, each a constraint on [`ClassDecl::var`].
    pub supers: Vec<Constraint>,
    /// The methods, in order. Method `k` of the module overall (classes in source order) is
    /// `ItemRef(Method, k)`.
    pub methods: Vec<MethodDecl>,
    /// What importers see: `Class(..)` the class and its methods, `Class` the name alone.
    pub visibility: Visibility,
}

/// One method of a class.
#[derive(Clone, Copy, Debug)]
pub struct MethodDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: ByteRange,
    /// Its annotation, which mentions the class's variable.
    pub annotation: AnnId,
    /// Its default definition (owned by [`Owner::Class`]), if any.
    pub default: Option<DefIndex>,
}

/// An instance declaration: `instance context => Class (Head vars…) where …`.
#[derive(Clone, Debug)]
pub struct InstanceDecl {
    /// The class.
    pub class: GlobalRef,
    /// The head's type constructor: a union, a primitive type or [`GlobalRef::LIST`].
    pub head: GlobalRef,
    /// The distinct variables the head applies it to, possibly fewer than its parameters
    /// (`Functor (Result e)`).
    pub vars: Vec<Symbol>,
    /// The constraints on [`InstanceDecl::vars`].
    pub context: Vec<Constraint>,
    /// Each method it defines (`ItemRef(Method, _)` of the class) with its definition (owned
    /// by [`Owner::Instance`]), in source order.
    pub methods: Vec<(GlobalRef, DefIndex)>,
    /// Byte range of the head.
    pub span: ByteRange,
}

/// A union type declaration.
#[derive(Clone, Debug)]
pub struct UnionDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: ByteRange,
    /// Type parameters.
    pub params: Vec<Symbol>,
    /// Constructors, in order. Constructor `k` of the module overall (unions in source order)
    /// is `ItemRef(Ctor, k)`.
    pub ctors: Vec<CtorDecl>,
    /// What importers see.
    pub visibility: Visibility,
    /// The classes its deriving clause names, each with its byte range.
    pub deriving: Vec<(GlobalRef, ByteRange)>,
}

/// One constructor of a union.
#[derive(Clone, Debug)]
pub struct CtorDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: ByteRange,
    /// Argument types (AnnIds in `extra`).
    pub args: Range<AnnId>,
}

/// A type alias declaration.
#[derive(Clone, Debug)]
pub struct AliasDecl {
    /// The name.
    pub name: Symbol,
    /// Byte range of the name.
    pub name_span: ByteRange,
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
    pub name_span: ByteRange,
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
    /// Where the declaration names it.
    pub name_span: ByteRange,
    /// The function it stands for, by name.
    pub func: Symbol,
    /// Associativity.
    pub assoc: Assoc,
    /// Precedence, 0 to 9.
    pub prec: u8,
    /// Whether the module exposes it.
    pub exposed: bool,
}

/// The context of an annotation as it is written, whether its classes exist or not.
#[derive(Clone, Debug, Default)]
pub struct WrittenContext {
    /// Its constraints.
    pub constraints: Vec<ByteRange>,
    /// Where the type after it starts.
    pub tipe: u32,
}

/// Whether `at` lies inside one of the sorted, disjoint `ranges`.
pub fn inside(ranges: &[ByteRange], at: ByteRange) -> bool {
    let i = ranges.partition_point(|r| r.start <= at.start);
    i > 0 && at.end <= ranges[i - 1].end
}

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
    /// Classes, in source order.
    pub classes: Vec<ClassDecl>,
    /// Instances, in source order.
    pub instances: Vec<InstanceDecl>,
    /// The context of each annotation that has one, by its root, sorted.
    pub contexts: Vec<(AnnId, Vec<Constraint>)>,
    /// Where a constraint can be added to each annotation, by its root, sorted.
    pub written_contexts: Vec<(AnnId, WrittenContext)>,
    /// The declarations with an error in their text, in order: nothing else is reported in them.
    pub flagged: Vec<ByteRange>,
    /// `let` definitions.
    pub let_defs: IndexVec<LetDefId, LetDef>,
    /// Expressions.
    pub exprs: IndexVec<ExprId, ExprKind>,
    /// The calls and `let`s that lines of a `do` became, ascending, and whether each is the first
    /// of its block, so the whole of it.
    pub do_lines: Vec<(ExprId, bool)>,
    /// Byte range of each expression.
    pub expr_span: IndexVec<ExprId, ByteRange>,
    /// Patterns.
    pub pats: IndexVec<PatId, PatKind>,
    /// Byte range of each pattern.
    pub pat_span: IndexVec<PatId, ByteRange>,
    /// Annotation nodes.
    pub anns: IndexVec<AnnId, AnnKind>,
    /// Byte range of each annotation node.
    pub ann_span: IndexVec<AnnId, ByteRange>,
    /// Locals: name and binder span.
    pub locals: IndexVec<LocalId, (Symbol, ByteRange)>,
    /// Variable-length children.
    extra: Vec<u32>,
    /// The pool of `Char` and `String` pattern literals: each distinct (kind, text) once, in
    /// first-occurrence order, its text exactly the `ES.String` Elm's parser builds
    /// (`Parse/String.hs`: escapes kept as written, `\u{…}` as `\uXXXX`, `'` in a string and
    /// `"` in a char escaped, a raw newline or CR in `"""` escaped), which exhaustiveness
    /// compares; [`literal::decode`] gives the bytes it denotes.
    pub pat_texts: Texts<u32>,
    /// The values of `Int` expression literals ([`Literal::Int`]), one per occurrence: Elm's
    /// wrapping 64-bit parse.
    pub lit_ints: IndexVec<LitId, i64>,
    /// The text of `Float` expression literals as written, and the decoded WTF-8 bytes of
    /// `String` and `Char` ones ([`literal::decode`]), one entry per occurrence: no interning,
    /// so no hashing on the way.
    pub lit_texts: Texts<LitId>,
}

impl Hir {
    /// An empty HIR of `module`.
    pub fn new(module: ModuleId) -> Self {
        Hir { module, ..Hir::default() }
    }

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

    /// Each of the module's methods, `ItemRef(Method, k)` at index `k` (classes in source
    /// order, then their methods).
    pub fn methods(&self) -> impl Iterator<Item = &MethodDecl> {
        self.classes.iter().flat_map(|c| &c.methods)
    }

    /// The class of method `item` (`ItemRef(Method, k)`), an index into [`Hir::classes`].
    pub fn method_class(&self, item: ItemRef) -> usize {
        let mut k = item.index() as usize;
        for (c, d) in self.classes.iter().enumerate() {
            if k < d.methods.len() {
                return c;
            }
            k -= d.methods.len();
        }
        unreachable!("method {} of {} classes", item.index(), self.classes.len())
    }

    /// The context of the annotation rooted at `ann` (empty if it has none).
    pub fn context(&self, ann: AnnId) -> &[Constraint] {
        match self.contexts.binary_search_by_key(&ann, |c| c.0) {
            Ok(i) => &self.contexts[i].1,
            Err(_) => &[],
        }
    }

    /// Whether `d` is in a recursive group.
    pub fn recursive(&self, d: DefIndex) -> bool {
        self.sccs().zip(&self.scc_recursive).any(|(g, &r)| r && g.contains(&d))
    }

    /// A `let`'s definitions (its `defs`, as `LetDefId`s) split into groups of mutually
    /// dependent definitions, in dependency order: each group ends at a definition marked
    /// [`LetDef::group_end`].
    pub fn let_groups(&self, defs: Range<LetDefId>) -> impl Iterator<Item = Range<LetDefId>> {
        let mut start = defs.start;
        self.extra[defs.as_usize()].split_inclusive(|&d| self.let_defs[LetDefId(d)].group_end).map(
            move |g| {
                let group = Range::new(start, g.len() as u32);
                start += group.len;
                group
            },
        )
    }

    /// The elements of a range.
    pub fn ids<T: Packed>(&self, r: Range<T>) -> impl ExactSizeIterator<Item = T> + '_ {
        self.extra[r.as_usize()].iter().map(|&x| T::unpack(x))
    }

    /// Element `i` of a range.
    pub fn at<T: Packed>(&self, r: Range<T>, i: usize) -> T {
        debug_assert!(i < r.len as usize, "element {i} of a range of {}", r.len);
        T::unpack(self.extra[r.start as usize + i])
    }

    /// The pairs of a pair range.
    pub fn pairs<A: Packed, B: Packed>(
        &self,
        r: Range<(A, B)>,
    ) -> impl ExactSizeIterator<Item = (A, B)> + '_ {
        debug_assert!(r.len % 2 == 0, "a pair range of odd length {}", r.len);
        self.extra[r.as_usize()]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&[a, b]| (A::unpack(a), B::unpack(b)))
    }

    /// Appends `items` to `extra`, returning their range.
    pub fn push_extra<T>(&mut self, items: impl IntoIterator<Item = u32>) -> Range<T> {
        let start = self.extra.len() as u32;
        self.extra.extend(items);
        Range::new(start, self.extra.len() as u32 - start)
    }
}
