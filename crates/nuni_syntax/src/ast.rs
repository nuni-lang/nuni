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

impl<'t> Module<'t> {
    /// The root of `tree`.
    pub fn of(tree: &'t SyntaxTree) -> Self {
        Module(Syntax::root(tree))
    }

    /// The items (header, imports, declarations, `Error` and `Eof`), last first.
    pub fn items_rev(self) -> Children<'t> {
        self.0.children_rev()
    }
}

impl<'t> ModuleHeader<'t> {
    /// The exposing list.
    pub fn exposing(self) -> Option<Exposing<'t>> {
        self.0.child_of(SyntaxKind::Exposing).and_then(|id| Exposing::cast(self.0.tree, id))
    }
}

impl Exposing<'_> {
    /// Whether this is `exposing (..)`.
    pub fn exposes_all(self) -> bool {
        self.0.child_of(SyntaxKind::ExposeAll).is_some()
    }

    /// Fills `out` with the exposed names (`ExposedName`), in source order.
    pub fn names_into(self, out: &mut Vec<NodeId>) {
        self.0.children_where(out, |k| k == SyntaxKind::ExposedName);
    }
}

impl<'t> ValueDecl<'t> {
    /// The type annotation, if any.
    pub fn annotation(self) -> Option<Annotation<'t>> {
        self.0.child_of(SyntaxKind::Annotation).and_then(|id| Annotation::cast(self.0.tree, id))
    }

    /// The defined name's token: the definition's, after the annotation if there is one (Elm
    /// locates a definition there; the annotation's name is only matched against it). When no
    /// token after the annotation repeats its name (a broken definition, whose next name may be
    /// one the parser skipped), the annotation's.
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

    /// Fills `out` with the parameter patterns, in source order.
    pub fn params_into(self, out: &mut Vec<NodeId>) {
        self.0.children_where(out, SyntaxKind::is_pattern);
    }

    /// The body: the last child, unless it is a parameter or the annotation.
    pub fn body(self) -> Option<NodeId> {
        body_of(self.0)
    }
}

impl Annotation<'_> {
    /// The annotated type.
    pub fn tipe(self) -> Option<NodeId> {
        self.0.last_child()
    }
}

impl ELambda<'_> {
    /// Fills `out` with the parameter patterns, in source order.
    pub fn params_into(self, out: &mut Vec<NodeId>) {
        self.0.children_where(out, SyntaxKind::is_pattern);
    }

    /// The body.
    pub fn body(self) -> Option<NodeId> {
        body_of(self.0)
    }
}

impl ECall<'_> {
    /// Fills `out` with the function, then the arguments.
    pub fn parts_into(self, out: &mut Vec<NodeId>) {
        self.0.children_into(out);
    }
}

impl EParen<'_> {
    /// The parenthesized expression.
    pub fn inner(self) -> Option<NodeId> {
        self.0.last_child()
    }
}

impl TCon<'_> {
    /// Whether the constructor is applied to arguments.
    pub fn has_args(self) -> bool {
        self.0.has_children()
    }
}

impl TArrow<'_> {
    /// Fills `out` with the argument types, then the result type.
    pub fn parts_into(self, out: &mut Vec<NodeId>) {
        self.0.children_into(out);
    }
}

impl TParen<'_> {
    /// The parenthesized type.
    pub fn inner(self) -> Option<NodeId> {
        self.0.last_child()
    }
}

/// The last child of a definition or lambda when it is its body (not a pattern or annotation).
fn body_of(s: Syntax<'_>) -> Option<NodeId> {
    let last = s.last_child()?;
    let kind = s.tree.node(last).kind;
    (!kind.is_pattern() && kind != SyntaxKind::Annotation).then_some(last)
}
