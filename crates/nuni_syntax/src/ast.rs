//! Typed views of the CST (architecture plan, Interfaces: `ast::Module`, `ast::LetExpr`, …).
//!
//! Every [`SyntaxKind`] has one `Copy` view: a tree reference and a [`NodeId`], built by
//! `cast`, which checks the kind. Accessors return `Option`, because a recovered tree may lack
//! any child.
//!
//! Accessors read the shape table's named items (`shape::SHAPES`, bound by `shape::bind`).
//!
//! **Cost.** An item accessor is O(arity) and allocates nothing (a recovered node's lenient
//! match aside): it matches the node's elements, last first, or, on a node that matches
//! strictly (no `IN_ERRORED`, or one `strict_inside_errored` admits) where the item's node kinds
//! are its own, scans the children by kind
//! (`shape::nodes`), stopping at a single item's child. Variable-length lists come through a
//! `*_into` helper that fills a caller-owned scratch `Vec` in source order, or as
//! [`Children`], an iterator in *reverse* source order. There is no indexed access, so walks
//! stay linear on 100,000-term chains.

pub use crate::cst::Children;
use crate::cst::{NodeId, SyntaxKind, SyntaxTree};
use crate::shape;

/// Any node: its kind and its children, untyped.
#[derive(Clone, Copy, Debug)]
pub struct Syntax<'t> {
    tree: &'t SyntaxTree,
    id: NodeId,
}

impl<'t> Syntax<'t> {
    /// The node `id` of `tree`.
    pub fn new(tree: &'t SyntaxTree, id: NodeId) -> Self {
        Syntax { tree, id }
    }

    /// The tree.
    pub fn tree(self) -> &'t SyntaxTree {
        self.tree
    }

    /// The node's ID.
    pub fn id(self) -> NodeId {
        self.id
    }

    /// The node's kind.
    pub fn kind(self) -> SyntaxKind {
        self.tree.node(self.id).kind
    }

    /// The children, last first (crate-private: readers outside go through accessors).
    pub(crate) fn children_rev(self) -> Children<'t> {
        self.tree.children_rev(self.id)
    }

    /// Fills `out` (cleared first) with the children in source order.
    pub(crate) fn children_into(self, out: &mut Vec<NodeId>) {
        out.clear();
        out.extend(self.children_rev());
        out.reverse();
    }
}

macro_rules! views {
    ($($(#[$doc:meta])* $name:ident = $kind:ident;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name<'t>(Syntax<'t>);

        impl<'t> $name<'t> {
            /// The node kind this view reads.
            pub(crate) const KIND: SyntaxKind = SyntaxKind::$kind;

            /// The view of `id`, if it has this kind.
            pub fn cast(tree: &'t SyntaxTree, id: NodeId) -> Option<Self> {
                (tree.node(id).kind == Self::KIND).then_some($name(Syntax { tree, id }))
            }

            /// The untyped node.
            pub fn syntax(self) -> Syntax<'t> {
                self.0
            }
        }
    )*};
}

views! {
    /// The root: header, imports and declarations, then `Eof`.
    Module = File;
    /// `module M exposing (…)`, `port module …` or `effect module … where { … } exposing (…)`.
    ModuleHeader = ModuleHeader;
    /// A module name in a header or an import.
    ModuleName = ModuleName;
    /// `where { command = C, subscription = S }`.
    EffectManager = EffectManager;
    /// One field of an effect manager.
    ManagerField = ManagerField;
    /// `exposing (…)`.
    Exposing = Exposing;
    /// `(..)` in an exposing list.
    ExposeAll = ExposeAll;
    /// A name in an exposing list, with `(..)` for a type's constructors.
    ExposedName = ExposedName;
    /// `(+)` in an exposing list.
    ExposedOperator = ExposedOperator;
    /// `import M as A exposing (…)`.
    Import = Import;
    /// `as A`.
    ImportAlias = ImportAlias;
    /// `infix left 6 (+) = add`.
    InfixDecl = InfixDecl;
    /// `name : type`.
    Annotation = Annotation;
    /// `[annotation] name params = body`, at the top level or in a `let`.
    ValueDecl = ValueDecl;
    /// `type alias Name vars = type`.
    TypeAlias = TypeAlias;
    /// `type Name vars = Variant | …`.
    CustomType = CustomType;
    /// One constructor of a custom type.
    Variant = Variant;
    /// `port name : type`.
    PortDecl = PortDecl;
    /// `class [ctx =>] Name a where …`.
    ClassDecl = ClassDecl;
    /// `instance [ctx =>] Class type where …`.
    InstanceDecl = InstanceDecl;
    /// `deriving (Ord)`.
    Deriving = Deriving;
    /// `Eq a =>` or `(Eq a, Show b) =>`.
    Context = Context;
    /// `Eq a`: a class applied to a type.
    Constraint = Constraint;
    /// A variable pattern.
    PVar = PVar;
    /// `_`.
    PAnything = PAnything;
    /// A literal pattern.
    PLiteral = PLiteral;
    /// A constructor pattern with its arguments.
    PCtor = PCtor;
    /// `()`.
    PUnit = PUnit;
    /// `(p)`.
    PParen = PParen;
    /// `(p, q, …)`.
    PTuple = PTuple;
    /// `[p, …]`.
    PList = PList;
    /// `p :: q :: …`, flat.
    PCons = PCons;
    /// `p as x`.
    PAs = PAs;
    /// `{ a, b }`.
    PRecord = PRecord;
    /// A literal.
    ELiteral = ELiteral;
    /// A variable or constructor.
    EVar = EVar;
    /// `\p … -> e`.
    ELambda = ELambda;
    /// `f a b`.
    ECall = ECall;
    /// `(e)`.
    EParen = EParen;
    /// `-e`.
    ENegate = ENegate;
    /// `a + b * c`, flat.
    EBinOps = EBinOps;
    /// `(+)`.
    EOperatorRef = EOperatorRef;
    /// `e.field`.
    EAccess = EAccess;
    /// `.field`.
    EAccessor = EAccessor;
    /// `[e, …]`.
    EList = EList;
    /// `(e, f, …)`.
    ETuple = ETuple;
    /// `()`.
    EUnit = EUnit;
    /// `{ f = e, … }`.
    ERecord = ERecord;
    /// `{ r | f = e, … }`.
    ERecordUpdate = ERecordUpdate;
    /// `if … then … else …`, flat over `else if`.
    EIf = EIf;
    /// `case e of …`.
    ECase = ECase;
    /// `let … in e`.
    LetExpr = ELet;
    /// `do` and its lines.
    EDo = EDo;
    /// `[glsl| … |]`.
    EGlsl = EGlsl;
    /// An operator in an `EBinOps` chain.
    Operator = Operator;
    /// `field = e`.
    EField = EField;
    /// `p -> e`.
    CaseBranch = CaseBranch;
    /// `pattern = e` in a `let`.
    LetDestructure = LetDestructure;
    /// `p <- e` in a `do`.
    DoBind = DoBind;
    /// `let` definitions in a `do`.
    DoLet = DoLet;
    /// A type variable.
    TVar = TVar;
    /// A type constructor with its arguments.
    TCon = TCon;
    /// A type variable applied to arguments.
    TApp = TApp;
    /// `a -> b -> c`, flat.
    TArrow = TArrow;
    /// `(t)`.
    TParen = TParen;
    /// `()`.
    TUnit = TUnit;
    /// `(a, b, …)`.
    TTuple = TTuple;
    /// `{ r | f : t, … }`.
    TRecord = TRecord;
    /// `f : t`.
    TField = TField;
    /// Skipped tokens.
    Error = Error;
    /// A required child that is absent.
    Missing = Missing;
    /// The end of the file, owning trailing trivia.
    Eof = Eof;
}

impl<'t> Syntax<'t> {
    /// The node bound to the item `pick` names, if any (a `Missing` included).
    fn node(self, pick: &shape::Pick) -> Option<NodeId> {
        let mut found = None;
        shape::nodes(self.tree, self.id, pick, |c| {
            found = Some(c);
            shape::Flow::Break(())
        });
        found
    }

    /// The token bound to the item `pick` names, if any.
    fn token(self, pick: &shape::TokenPick) -> Option<u32> {
        shape::token(self.tree, self.id, pick)
    }

    /// Fills `out` (cleared first) with the nodes bound to the items `pick` names, in source order.
    fn nodes_into(self, pick: &shape::Pick, out: &mut Vec<NodeId>) {
        out.clear();
        shape::nodes(self.tree, self.id, pick, |c| {
            out.push(c);
            shape::Flow::Continue(())
        });
        out.reverse();
    }

    /// Fills `out` (cleared first) with the tokens bound to the item `pick` names, in source
    /// order.
    fn tokens_into(self, pick: &shape::TokensPick, out: &mut Vec<u32>) {
        out.clear();
        shape::tokens(self.tree, self.id, pick, |t| out.push(t));
        out.reverse();
    }
}

/// Accessors over the shape table's named items (`shape::SHAPES`): `token` gives the token
/// index, `node` the node (of several kinds, or a `Missing`), `view` the typed view (`None`
/// for a node of another kind, such as a `Missing`), and `nodes`/`tokens` fill a caller's
/// `Vec` in source order.
macro_rules! items {
    ($($view:ident { $($(#[$doc:meta])* $how:ident $f:ident = $item:literal $(: $v:ident)?;)* })*) => {$(
        impl<'t> $view<'t> {
            $(items!(@ $how $view $(#[$doc])* $f $item $(: $v)?);)*
        }
    )*};
    (@token $view:ident $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<u32> {
            static PICK: shape::TokenPick = shape::TokenPick::new($view::KIND, $item);
            self.0.token(&PICK)
        }
    };
    (@node $view:ident $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<NodeId> {
            static PICK: shape::Pick = shape::Pick::new($view::KIND, &[$item]);
            self.0.node(&PICK)
        }
    };
    (@view $view:ident $(#[$doc:meta])* $f:ident $item:literal : $v:ident) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<$v<'t>> {
            static PICK: shape::Pick = shape::Pick::new($view::KIND, &[$item]);
            self.0.node(&PICK).and_then(|id| $v::cast(self.0.tree, id))
        }
    };
    (@nodes $view:ident $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self, out: &mut Vec<NodeId>) {
            static PICK: shape::Pick = shape::Pick::new($view::KIND, &[$item]);
            self.0.nodes_into(&PICK, out);
        }
    };
    (@tokens $view:ident $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self, out: &mut Vec<u32>) {
            static PICK: shape::TokensPick = shape::TokensPick::new($view::KIND, $item);
            self.0.tokens_into(&PICK, out);
        }
    };
}

items! {
    Module {
        /// The module's header.
        view header = "header": ModuleHeader;
        /// The imports (`Import`), in source order.
        nodes imports_into = "import";
    }
    ModuleHeader {
        /// The module's name.
        view name = "name": ModuleName;
        /// An effect module's manager.
        view manager = "manager": EffectManager;
        /// The exposing list.
        view exposing = "exposing": Exposing;
        /// The module's doc comment.
        token doc = "doc";
    }
    ModuleName {
        /// The name's token (`A` or `A.B.C`).
        token name = "name";
    }
    EffectManager {
        /// The fields (`ManagerField`), in source order.
        nodes fields_into = "field";
    }
    ManagerField {
        /// `command` or `subscription`.
        token name = "name";
        /// The type the field names.
        token tipe = "tipe";
    }
    Exposing {
        /// The exposed items (`ExposedName`, `ExposedOperator`), in source order.
        nodes items_into = "item";
    }
    ExposedName {
        /// The exposed name.
        token name = "name";
        /// The `(` of `(..)`, exposing a type's constructors.
        token all = "all";
    }
    ExposedOperator {
        /// The operator's characters.
        tokens ops_into = "op";
    }
    Import {
        /// The imported module's name.
        view name = "name": ModuleName;
        /// `as A`.
        view alias = "alias": ImportAlias;
        /// The exposing list.
        view exposing = "exposing": Exposing;
    }
    ImportAlias {
        /// The alias.
        token name = "name";
    }
    InfixDecl {
        /// `left`, `right` or `non`.
        token associativity = "associativity";
        /// The precedence digit.
        token precedence = "precedence";
        /// The operator's characters.
        tokens ops_into = "op";
        /// The function's name.
        token function = "function";
    }
    Annotation {
        /// The annotated name.
        token name = "name";
        /// The context in front of the type.
        view context = "context": Context;
        /// The annotated type.
        node tipe = "tipe";
    }
    ClassDecl {
        /// The doc comment.
        token doc = "doc";
        /// The superclasses.
        view context = "context": Context;
        /// The class's name.
        token name = "name";
        /// The class's type variable.
        token var = "var";
        /// The methods (`Annotation`, or `ValueDecl` with a default definition), in source
        /// order.
        nodes methods_into = "method";
    }
    InstanceDecl {
        /// The doc comment.
        token doc = "doc";
        /// The constraints on the head's variables.
        view context = "context": Context;
        /// The class and the type the instance is for.
        view head = "head": Constraint;
        /// The method definitions (`ValueDecl`), in source order.
        nodes methods_into = "method";
    }
    Deriving {
        /// The derived classes' names, in source order.
        tokens classes_into = "class";
    }
    Context {
        /// The constraints (`Constraint`), in source order.
        nodes constraints_into = "constraint";
    }
    Constraint {
        /// The class's name, qualified or not.
        token class = "class";
        /// The constrained type.
        node arg = "arg";
    }
    ValueDecl {
        /// The doc comment.
        token doc = "doc";
        /// The type annotation.
        view annotation = "annotation": Annotation;
        /// The defined name (the item; [`ValueDecl::name_token`] is the top level's rule).
        token name = "name";
        /// Fills `out` with the parameter patterns, in source order.
        nodes params_into = "param";
        /// The body.
        node body = "body";
    }
    TypeAlias {
        /// The doc comment.
        token doc = "doc";
        /// The alias's name.
        token name = "name";
        /// The type variables, in source order.
        tokens vars_into = "var";
        /// The aliased type.
        node tipe = "tipe";
    }
    CustomType {
        /// The doc comment.
        token doc = "doc";
        /// The type's name.
        token name = "name";
        /// The type variables, in source order.
        tokens vars_into = "var";
        /// The constructors (`Variant`), in source order.
        nodes variants_into = "variant";
        /// The deriving clause.
        view deriving = "deriving": Deriving;
    }
    Variant {
        /// The constructor's name.
        token name = "name";
        /// The argument types, in source order.
        nodes args_into = "arg";
    }
    PortDecl {
        /// The doc comment.
        token doc = "doc";
        /// The port's name.
        token name = "name";
        /// The port's type.
        node tipe = "tipe";
    }
    PVar {
        /// The bound name.
        token name = "name";
    }
    PLiteral {
        /// The literal.
        token literal = "literal";
    }
    PCtor {
        /// The constructor's name.
        token name = "name";
        /// The argument patterns, in source order.
        nodes args_into = "arg";
    }
    PParen {
        /// The parenthesized pattern.
        node inner = "inner";
    }
    PTuple {
        /// The parts, in source order.
        nodes parts_into = "part";
    }
    PList {
        /// The items, in source order.
        nodes items_into = "item";
    }
    PCons {
        /// The parts, in source order.
        nodes parts_into = "part";
    }
    PAs {
        /// The aliased pattern.
        node inner = "inner";
        /// The alias.
        token name = "name";
    }
    PRecord {
        /// The field names, in source order.
        tokens fields_into = "field";
    }
    ELiteral {
        /// The literal.
        token literal = "literal";
    }
    EVar {
        /// The name, qualified or not.
        token name = "name";
    }
    ELambda {
        /// Fills `out` with the parameter patterns, in source order.
        nodes params_into = "param";
        /// The body.
        node body = "body";
    }
    ECall {
        /// The function.
        node callee = "callee";
        /// The arguments, in source order.
        nodes args_into = "arg";
    }
    EParen {
        /// The parenthesized expression.
        node inner = "inner";
    }
    ENegate {
        /// The negated term.
        node inner = "inner";
    }
    EBinOps {
        /// The operands, in source order.
        nodes operands_into = "operand";
        /// The operators (`Operator`), in source order.
        nodes ops_into = "op";
    }
    EOperatorRef {
        /// The operator's characters.
        tokens ops_into = "op";
    }
    EAccess {
        /// The accessed record.
        node record = "record";
        /// The field name.
        token field = "field";
    }
    EAccessor {
        /// The field name.
        token field = "field";
    }
    EList {
        /// The items, in source order.
        nodes items_into = "item";
    }
    ETuple {
        /// The parts, in source order.
        nodes parts_into = "part";
    }
    ERecord {
        /// The fields (`EField`), in source order.
        nodes fields_into = "field";
    }
    ERecordUpdate {
        /// The updated record's name.
        token record = "record";
        /// The fields (`EField`), in source order.
        nodes fields_into = "field";
    }
    EIf {
        /// The conditions, in source order.
        nodes conditions_into = "condition";
        /// The branches taken when a condition holds, in source order.
        nodes thens_into = "then";
        /// The final `else` branch.
        node otherwise = "otherwise";
    }
    ECase {
        /// The scrutinee.
        node scrutinee = "scrutinee";
        /// The branches (`CaseBranch`), in source order.
        nodes branches_into = "branch";
    }
    LetExpr {
        /// The definitions (`ValueDecl`, `LetDestructure`), in source order.
        nodes defs_into = "def";
        /// The body.
        node body = "body";
    }
    EDo {
        /// The lines (`DoBind`, `DoLet` and expressions, the last an expression), in source order.
        nodes lines_into = "line";
    }
    DoBind {
        /// The pattern.
        node pattern = "pattern";
        /// The step.
        node step = "step";
    }
    DoLet {
        /// The definitions (`ValueDecl`, `LetDestructure`), in source order.
        nodes defs_into = "def";
    }
    Operator {
        /// The operator's characters.
        tokens ops_into = "op";
    }
    EField {
        /// The field name.
        token name = "name";
        /// The field's value.
        node value = "value";
    }
    CaseBranch {
        /// The pattern.
        node pattern = "pattern";
        /// The body.
        node body = "body";
    }
    LetDestructure {
        /// The pattern.
        node pattern = "pattern";
        /// The body.
        node body = "body";
    }
    TVar {
        /// The variable.
        token name = "name";
    }
    TCon {
        /// The type's name, qualified or not.
        token name = "name";
        /// The argument types, in source order.
        nodes args_into = "arg";
    }
    TApp {
        /// The applied variable.
        token head = "head";
        /// The argument types, in source order.
        nodes args_into = "arg";
    }
    TArrow {
        /// Fills `out` with the argument types, then the result type.
        nodes parts_into = "part";
    }
    TParen {
        /// The parenthesized type.
        node inner = "inner";
    }
    TTuple {
        /// The parts, in source order.
        nodes parts_into = "part";
    }
    TRecord {
        /// The extended record variable (`{ r | … }`).
        token extends = "extends";
        /// The fields (`TField`), in source order.
        nodes fields_into = "field";
    }
    TField {
        /// The field name.
        token name = "name";
        /// The field's type.
        node tipe = "tipe";
    }
}

impl<'t> Module<'t> {
    /// The root of `tree`.
    pub fn of(tree: &'t SyntaxTree) -> Self {
        Module(Syntax::new(tree, tree.root()))
    }

    /// The items (header, imports, declarations, `Error` and `Eof`), last first.
    pub fn items_rev(self) -> Children<'t> {
        self.0.children_rev()
    }

    /// Fills `out` (cleared first) with the items, in source order.
    pub fn items_into(self, out: &mut Vec<NodeId>) {
        self.0.children_into(out);
    }

    /// Fills `out` (cleared first) with the top-level items as [`Decl`]s, in source order
    /// (`Eof` left out).
    pub fn decls_into(self, out: &mut Vec<Decl<'t>>) {
        out.clear();
        let tree = self.0.tree;
        out.extend(
            self.items_rev()
                .filter(|&c| tree.node(c).kind != SyntaxKind::Eof)
                .map(|c| Decl::of(tree, c)),
        );
        out.reverse();
    }
}

/// Sum views: one enum per category of node, with a variant per kind the shape table allows
/// there (`shape::EXPR`, `PATTERN`, `TYPE`, and `File`'s items but `Eof`; checked by a test),
/// and `Hole` for the recovery nodes `Missing` and `Error`. A consumer matches them
/// exhaustively, so a new kind lists every place that must handle it.
macro_rules! sums {
    ($($(#[$doc:meta])* $sum:ident { $($variant:ident($view:ident),)* })*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug)]
        pub enum $sum<'t> {
            $(
                #[doc = concat!("A `", stringify!($view), "` node.")]
                $variant($view<'t>),
            )*
            /// A `Missing` or `Error` node: what recovery left in this place.
            Hole(Syntax<'t>),
        }

        impl<'t> $sum<'t> {
            /// The kinds of the variants but `Hole`, as a bit set.
            #[cfg(test)]
            pub(crate) const KINDS: shape::Kinds = 0 $(| shape::kind_bit($view::KIND))*;

            /// The view of `id`. A node of another kind is a broken invariant: the shape table
            /// allows only these here.
            #[inline]
            pub fn of(tree: &'t SyntaxTree, id: NodeId) -> Self {
                let s = Syntax { tree, id };
                match tree.node(id).kind {
                    $($view::KIND => $sum::$variant($view(s)),)*
                    SyntaxKind::Missing | SyntaxKind::Error => $sum::Hole(s),
                    k => unreachable!("a {} node of kind {k:?}", stringify!($sum)),
                }
            }

            /// The untyped node.
            #[inline]
            pub fn syntax(self) -> Syntax<'t> {
                match self {
                    $($sum::$variant(v) => v.0,)*
                    $sum::Hole(s) => s,
                }
            }
        }
    )*};
}

sums! {
    /// An expression.
    Expr {
        Literal(ELiteral),
        Var(EVar),
        Lambda(ELambda),
        Call(ECall),
        Paren(EParen),
        Negate(ENegate),
        BinOps(EBinOps),
        OperatorRef(EOperatorRef),
        Access(EAccess),
        Accessor(EAccessor),
        List(EList),
        Tuple(ETuple),
        Unit(EUnit),
        Record(ERecord),
        RecordUpdate(ERecordUpdate),
        If(EIf),
        Case(ECase),
        Let(LetExpr),
        Do(EDo),
        Glsl(EGlsl),
    }
    /// A pattern.
    Pattern {
        Anything(PAnything),
        Var(PVar),
        Ctor(PCtor),
        Literal(PLiteral),
        Unit(PUnit),
        Paren(PParen),
        Tuple(PTuple),
        List(PList),
        Record(PRecord),
        Cons(PCons),
        As(PAs),
    }
    /// A type.
    Type {
        Con(TCon),
        Var(TVar),
        Unit(TUnit),
        Paren(TParen),
        Tuple(TTuple),
        Record(TRecord),
        Arrow(TArrow),
        App(TApp),
    }
    /// A top-level item of a module: its header, an import, an infix or a declaration; a
    /// top-level `Error` (an unparsable stretch) is the hole.
    Decl {
        Header(ModuleHeader),
        Import(Import),
        Infix(InfixDecl),
        Value(ValueDecl),
        Alias(TypeAlias),
        Union(CustomType),
        Port(PortDecl),
        Class(ClassDecl),
        Instance(InstanceDecl),
    }
}

impl Exposing<'_> {
    /// Whether this is `exposing (..)`.
    pub fn exposes_all(self) -> bool {
        static ALL: shape::Pick = shape::Pick::new(Exposing::KIND, &["all"]);
        self.0.node(&ALL).is_some_and(|id| self.0.tree.node(id).kind == SyntaxKind::ExposeAll)
    }
}

impl EIf<'_> {
    /// Its expressions in source order: each condition and its branch, then the `else`
    /// branch. One read, where [`EIf::conditions_into`], [`EIf::thens_into`] and
    /// [`EIf::otherwise`] each match the node (their items share kinds; this one's are all of
    /// its children, so a strict node is scanned by kind).
    pub fn parts_into(self, out: &mut Vec<NodeId>) {
        static PARTS: shape::Pick =
            shape::Pick::new(EIf::KIND, &["condition", "then", "otherwise"]);
        self.0.nodes_into(&PARTS, out);
    }
}

impl ValueDecl<'_> {
    /// The defined name's token: the definition's (Elm locates a definition there; the
    /// annotation's name is only matched against it), else, in a definition broken before its
    /// name, the annotation's.
    pub fn name_token(self) -> Option<u32> {
        self.name().or_else(|| self.annotation()?.name())
    }

    /// Whether it takes parameters.
    pub fn has_params(self) -> bool {
        static PARAM: shape::Pick = shape::Pick::new(ValueDecl::KIND, &["param"]);
        self.0.node(&PARAM).is_some()
    }

    /// The name a `let` binds: the annotation's when annotated (Elm locates a local
    /// definition there), else the definition's.
    pub fn binder(self) -> Option<u32> {
        match self.annotation() {
            Some(a) => a.name(),
            None => self.name(),
        }
    }
}

impl ECall<'_> {
    /// Fills `out` with the function, then the arguments.
    pub fn parts_into(self, out: &mut Vec<NodeId>) {
        static PARTS: shape::Pick = shape::Pick::new(ECall::KIND, &["callee", "arg"]);
        self.0.nodes_into(&PARTS, out);
    }
}

impl TCon<'_> {
    /// Whether the constructor is applied to arguments.
    pub fn has_args(self) -> bool {
        static ARG: shape::Pick = shape::Pick::new(TCon::KIND, &["arg"]);
        self.0.node(&ARG).is_some()
    }
}
