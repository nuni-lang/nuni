//! Typed views of the CST (architecture plan, Interfaces: `ast::Module`, `ast::LetExpr`, …).
//!
//! Every [`SyntaxKind`] has one `Copy` view: a tree reference and a [`NodeId`], built by
//! `cast`, which checks the kind. Accessors return `Option`, because a recovered tree may lack
//! any child.
//!
//! **Cost.** Nodes are stored in postorder, so children are reached from the node's end:
//! a child fixed at the end (a body, a record, an inner expression) is O(1), and one fixed at
//! the front is O(arity). Variable-length child lists come only as [`Children`], a
//! non-allocating iterator in *reverse* source order, or through a `*_into` helper that fills
//! a caller-owned scratch `Vec` in source order. There is no indexed access, so walks stay
//! linear on 100,000-term chains.

use crate::cst::{Node, NodeId, SyntaxKind, SyntaxTree};
use crate::shape::{self, Elem};

/// The children of a node, last first: each step skips one child's whole subtree.
#[derive(Clone, Debug)]
pub struct Children<'t> {
    nodes: &'t [Node],
    /// The first index of the parent's subtree.
    first: u32,
    /// One past the next child to yield.
    cur: u32,
}

impl Iterator for Children<'_> {
    type Item = NodeId;

    #[inline]
    fn next(&mut self) -> Option<NodeId> {
        if self.cur <= self.first {
            return None;
        }
        let child = self.cur - 1;
        self.cur = child + 1 - self.nodes[child as usize].subtree_size;
        Some(NodeId(child))
    }
}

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

    /// The tree's root.
    pub fn root(tree: &'t SyntaxTree) -> Self {
        Syntax { tree, id: tree.root() }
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

    /// The children, last first.
    pub fn children_rev(self) -> Children<'t> {
        let n = self.tree.node(self.id);
        Children { nodes: &self.tree.nodes, first: self.id.0 + 1 - n.subtree_size, cur: self.id.0 }
    }

    /// Fills `out` (cleared first) with the children in source order.
    pub fn children_into(self, out: &mut Vec<NodeId>) {
        out.clear();
        out.extend(self.children_rev());
        out.reverse();
    }

    /// Fills `out` (cleared first) with the children for which `keep` holds, in source order.
    pub fn children_where(self, out: &mut Vec<NodeId>, keep: impl Fn(SyntaxKind) -> bool) {
        out.clear();
        out.extend(self.children_rev().filter(|&c| keep(self.tree.node(c).kind)));
        out.reverse();
    }

    /// The last child: O(1).
    pub fn last_child(self) -> Option<NodeId> {
        self.children_rev().next()
    }

    /// The first child of kind `kind`: O(arity).
    pub fn child_of(self, kind: SyntaxKind) -> Option<NodeId> {
        self.children_rev().filter(|&c| self.tree.node(c).kind == kind).last()
    }

    /// Whether the node has any child: O(1).
    pub fn has_children(self) -> bool {
        self.tree.node(self.id).subtree_size > 1
    }

    /// The node's first significant token (its name, for a definition), if any.
    pub fn first_token(self) -> Option<u32> {
        self.tree.first_significant(self.id)
    }
}

macro_rules! views {
    ($($(#[$doc:meta])* $name:ident = $kind:ident;)*) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug)]
        pub struct $name<'t>(Syntax<'t>);

        impl<'t> $name<'t> {
            /// The view of `id`, if it has this kind.
            pub fn cast(tree: &'t SyntaxTree, id: NodeId) -> Option<Self> {
                (tree.node(id).kind == SyntaxKind::$kind).then_some($name(Syntax { tree, id }))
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
    /// A type variable.
    TVar = TVar;
    /// A type constructor with its arguments.
    TCon = TCon;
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
        shape::nodes(self.tree, self.id, pick).next()
    }

    /// The token bound to item `name`, if any.
    fn token(self, name: &str) -> Option<u32> {
        let mut found = None;
        shape::bind(self.tree, self.id, |e, n| {
            if let (Elem::Token(t), true) = (e, n == name) {
                found = Some(t);
            }
        });
        found
    }

    /// Fills `out` (cleared first) with the nodes bound to the items `pick` names, in source order.
    fn nodes_into(self, pick: &shape::Pick, out: &mut Vec<NodeId>) {
        out.clear();
        out.extend(shape::nodes(self.tree, self.id, pick));
        out.reverse();
    }

    /// Fills `out` (cleared first) with the tokens bound to item `name`, in source order.
    fn tokens_into(self, name: &str, out: &mut Vec<u32>) {
        out.clear();
        shape::bind(self.tree, self.id, |e, n| {
            if let (Elem::Token(t), true) = (e, n == name) {
                out.push(t);
            }
        });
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
            $(items!(@ $how $(#[$doc])* $f $item $(: $v)?);)*
        }
    )*};
    (@token $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<u32> {
            self.0.token($item)
        }
    };
    (@node $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<NodeId> {
            static PICK: shape::Pick = shape::Pick::new(&[$item]);
            self.0.node(&PICK)
        }
    };
    (@view $(#[$doc:meta])* $f:ident $item:literal : $v:ident) => {
        $(#[$doc])*
        pub fn $f(self) -> Option<$v<'t>> {
            static PICK: shape::Pick = shape::Pick::new(&[$item]);
            self.0.node(&PICK).and_then(|id| $v::cast(self.0.tree, id))
        }
    };
    (@nodes $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self, out: &mut Vec<NodeId>) {
            static PICK: shape::Pick = shape::Pick::new(&[$item]);
            self.0.nodes_into(&PICK, out);
        }
    };
    (@tokens $(#[$doc:meta])* $f:ident $item:literal) => {
        $(#[$doc])*
        pub fn $f(self, out: &mut Vec<u32>) {
            self.0.tokens_into($item, out);
        }
    };
}

items! {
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
        /// The annotated type.
        node tipe = "tipe";
    }
    ValueDecl {
        /// The doc comment.
        token doc = "doc";
        /// The type annotation.
        view annotation = "annotation": Annotation;
        /// Fills `out` with the parameter patterns, in source order.
        nodes params_into = "param";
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
        Module(Syntax::root(tree))
    }

    /// The items (header, imports, declarations, `Error` and `Eof`), last first.
    pub fn items_rev(self) -> Children<'t> {
        self.0.children_rev()
    }

    /// Fills `out` (cleared first) with the items, in source order.
    pub fn items_into(self, out: &mut Vec<NodeId>) {
        self.0.children_into(out);
    }
}

impl Exposing<'_> {
    /// Whether this is `exposing (..)`.
    pub fn exposes_all(self) -> bool {
        static ALL: shape::Pick = shape::Pick::new(&["all"]);
        self.0.node(&ALL).is_some_and(|id| self.0.tree.node(id).kind == SyntaxKind::ExposeAll)
    }

    /// Fills `out` with the exposed names (`ExposedName`), in source order.
    pub fn names_into(self, out: &mut Vec<NodeId>) {
        self.items_into(out);
        out.retain(|&id| self.0.tree.node(id).kind == SyntaxKind::ExposedName);
    }
}

impl ValueDecl<'_> {
    /// The defined name's token: the definition's, after the annotation if there is one (Elm
    /// locates a definition there; the annotation's name is only matched against it). When no
    /// token after the annotation repeats its name (a broken definition, whose next name may be
    /// one the parser skipped), the annotation's. (A rule over tokens, not the item `name`: it
    /// keeps today's answer on a definition broken after its annotation; plan E4, Amendments.)
    pub fn name_token(self) -> Option<u32> {
        let tree = self.0.tree;
        let first = self.0.first_token()?;
        let defined = self.annotation().and_then(|ann| {
            let after = tree.node(ann.syntax().id).end_token..tree.node(self.0.id).end_token;
            let syms = &tree.name_syms;
            tree.first_significant_in(after)
                .filter(|&t| syms.get(t).is_some() && syms.get(t) == syms.get(first))
        });
        Some(defined.unwrap_or(first))
    }

    /// The body; in a definition broken after its annotation, the skipped rest (today's
    /// answer, kept until E5 reads recovered definitions; plan E4, Amendments).
    pub fn body(self) -> Option<NodeId> {
        static BODY: shape::Pick = shape::Pick::new(&["body"]);
        static SKIPPED: shape::Pick = shape::Pick::new(&["skipped"]);
        self.0.node(&BODY).or_else(|| self.0.node(&SKIPPED))
    }
}

impl ECall<'_> {
    /// Fills `out` with the function, then the arguments.
    pub fn parts_into(self, out: &mut Vec<NodeId>) {
        static PARTS: shape::Pick = shape::Pick::new(&["callee", "arg"]);
        self.0.nodes_into(&PARTS, out);
    }
}

impl TCon<'_> {
    /// Whether the constructor is applied to arguments.
    pub fn has_args(self) -> bool {
        static ARG: shape::Pick = shape::Pick::new(&["arg"]);
        self.0.node(&ARG).is_some()
    }
}
