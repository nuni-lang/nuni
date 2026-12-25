//! The lossless concrete syntax tree.
//!
//! One flat array of [`Node`]s per file, in **postorder** (children before their parent),
//! as in the Carbon toolchain's parse tree. A node's subtree is the contiguous range
//! `[id + 1 - subtree_size, id]`. The parser appends a node when it closes, so wrapping an
//! already-built prefix (application `f a b`, `a -> b`) needs no fixup: construction is O(n).
//!
//! Each node covers a half-open token range `[first_token, end_token)`. Children are ordered
//! and disjoint and lie inside their parent; tokens of the parent that lie in no child (its
//! keywords and punctuation, and trivia between children) belong to the parent. A node owns
//! its leading trivia: its range starts right after the previous significant token. The root
//! covers `[0, n)`, and its last child is an [`SyntaxKind::Eof`] node owning trailing trivia.
//! [`SyntaxTree::verify`] checks all of this (I3).
//!
//! Recovery adds [`SyntaxKind::Error`] nodes, which wrap skipped tokens, and
//! [`SyntaxKind::Missing`] nodes, which have an empty range and stand where a required child
//! is absent. Printing concatenates the token bytes, so the tree is lossless (I2).

use nuni_base::{ByteRange, Diagnostic, Idx, newtype_index};

use crate::lex::{NameSyms, TokenKind, Tokens};

newtype_index!(
    /// A node in a [`SyntaxTree`].
    pub struct NodeId;
);

/// The kind of a CST node. Tokens are not nodes: a node's own tokens (keywords, names,
/// punctuation) are the ones in its range that lie in no child. Each kind's shape, its own
/// tokens and children in order, is declared in [`crate::shape::SHAPES`].
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u16)]
pub enum SyntaxKind {
    /// The whole file: `ModuleHeader?`, `Import*`, `InfixDecl*`, declarations, `Eof`.
    File,
    /// `module M exposing (…)`, `port module …`, or `effect module M where { … } exposing (…)`;
    /// the keywords are its tokens, and the module doc comment (if any) is its last token.
    ModuleHeader,
    /// A module name (`A.B`).
    ModuleName,
    /// `where { command = C, subscription = S }` in an effect module header.
    EffectManager,
    /// `command = C` or `subscription = S`.
    ManagerField,
    /// `exposing (…)`'s parenthesized list.
    Exposing,
    /// `(..)` in an exposing list.
    ExposeAll,
    /// A lower or upper name in an exposing list, with `(..)` for a type's constructors.
    ExposedName,
    /// `(op)` in an exposing list.
    ExposedOperator,
    /// `import A.B as C exposing (…)`.
    Import,
    /// `as C` in an import.
    ImportAlias,
    /// `infix left 6 (op) = name` (kernel packages only).
    InfixDecl,
    /// `name : type`, inside the `ValueDecl` it annotates.
    Annotation,
    /// `[doc] [Annotation] name p … = expr`.
    ValueDecl,
    /// `type alias Name a = type`.
    TypeAlias,
    /// `type Name a = Variant | … [deriving (…)]`.
    CustomType,
    /// `Ctor t …` in a custom type.
    Variant,
    /// `port name : type`.
    PortDecl,
    /// `class [ctx =>] Name a where …`: its methods are `Annotation`s, or `ValueDecl`s when
    /// they have a default definition.
    ClassDecl,
    /// `instance [ctx =>] Class type where …`: its head is a `Constraint`, its methods
    /// `ValueDecl`s.
    InstanceDecl,
    /// `deriving (Ord)`, ending a custom type: the classes are its own tokens.
    Deriving,
    /// `Eq a =>` or `(Eq a, Show b) =>`: the constraints in front of an annotation's type or
    /// a class's or instance's head.
    Context,
    /// `Eq a`, `Functor (Result e)`: a class applied to one type, in a context or as an
    /// instance's head.
    Constraint,

    /// A variable pattern.
    PVar,
    /// `_`.
    PAnything,
    /// A literal pattern: an int, string or char.
    PLiteral,
    /// `Ctor p …` (qualified or not).
    PCtor,
    /// `()`.
    PUnit,
    /// `(p)`.
    PParen,
    /// `(p, q, …)`.
    PTuple,
    /// `[p, …]`.
    PList,
    /// `p :: q :: …`, flat.
    PCons,
    /// `p as name`.
    PAs,
    /// `{ a, b }`.
    PRecord,

    /// A literal expression.
    ELiteral,
    /// A variable or constructor reference, qualified or not.
    EVar,
    /// `\p … -> e`.
    ELambda,
    /// `f a b`: the function, then the arguments.
    ECall,
    /// `(e)`.
    EParen,
    /// `-e`: negation of a term.
    ENegate,
    /// `a + b * c`, flat: operands with `Operator` nodes between them; precedence is
    /// resolved by canonicalization.
    EBinOps,
    /// `(+)`: an operator as a function.
    EOperatorRef,
    /// `e.field`: the record, then the field name (its own token).
    EAccess,
    /// `.field`: an accessor function.
    EAccessor,
    /// `[e, …]`.
    EList,
    /// `(e, f, …)`.
    ETuple,
    /// `()`.
    EUnit,
    /// `{ f = e, … }`.
    ERecord,
    /// `{ r | f = e, … }`: the record name is the node's own token.
    ERecordUpdate,
    /// `if c then e else …`, flat: conditions and branches alternating, then the final else.
    EIf,
    /// `case e of p -> e …`: the scrutinee, then `CaseBranch` nodes.
    ECase,
    /// `let defs in e`: `ValueDecl` and `LetDestructure` nodes, then the body.
    ELet,
    /// `do` and its lines: `DoBind` and `DoLet` nodes and expressions, the last an expression.
    EDo,
    /// `[glsl| … |]` (rejected: GLSL is not supported).
    EGlsl,

    /// An operator in a chain: one or more touching operator-character tokens.
    Operator,
    /// `field = e` in a record or an update.
    EField,
    /// `p -> e` in a `case`.
    CaseBranch,
    /// `pattern = e` in a `let`.
    LetDestructure,
    /// `p <- e` in a `do`.
    DoBind,
    /// `let defs` without `in` in a `do`.
    DoLet,

    /// A type variable.
    TVar,
    /// A named type with its arguments: `Maybe a`, `Dict.Dict k v`.
    TCon,
    /// A type variable applied to arguments: `f a`, `m (List b)`.
    TApp,
    /// `a -> b -> c`, flat.
    TArrow,
    /// `(t)`.
    TParen,
    /// `()`.
    TUnit,
    /// `(t, u, …)`.
    TTuple,
    /// `{ f : t, … }` or `{ r | f : t, … }`; an extension variable is the record's own token.
    TRecord,
    /// `f : t` in a record type.
    TField,

    /// Skipped tokens.
    Error,
    /// A required child that is absent (empty range).
    Missing,
    /// The end of the file, owning trailing trivia.
    Eof,
}

/// The children of a node, last first. In postorder a node's last child ends just before it,
/// and each child's subtree just after its previous sibling, so each step skips one subtree.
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

impl Node {
    /// On a top-level node (header, import, declaration, or the `Error` node that ends one):
    /// the parser reported an error in its item (plan M5, recovery).
    pub const ERRORED: u16 = 1;

    /// In an item with [`Node::ERRORED`]: on each node the parser met an error inside (between
    /// its start and its finish) and on each `Missing` node, or on every node when the item was
    /// flagged otherwise (a lexical error, the depth limit). The node may match its shape only
    /// leniently. A node without it matches strictly (`shape::conforms`), so accessors take the
    /// one-pass path there.
    pub const IN_ERRORED: u16 = 2;

    /// Whether [`Node::ERRORED`] is set.
    pub fn errored(&self) -> bool {
        self.flags & Self::ERRORED != 0
    }
}

/// One CST node: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Node {
    /// The kind.
    pub kind: SyntaxKind,
    /// Bit flags: [`Node::ERRORED`] on a top-level node, [`Node::IN_ERRORED`] on the nodes of
    /// such an item that may match only leniently; the rest reserved.
    pub flags: u16,
    /// The first token, inclusive.
    pub first_token: u32,
    /// One past the last token.
    pub end_token: u32,
    /// Number of nodes in this subtree, this node included.
    pub subtree_size: u32,
}

const _: () = assert!(size_of::<Node>() == 16);

/// A parsed file: tokens, nodes, names and syntax diagnostics.
#[derive(Debug)]
pub struct SyntaxTree {
    /// The token stream.
    pub tokens: Tokens,
    /// Nodes in postorder; the root is last.
    pub nodes: Vec<Node>,
    /// Name symbols of name-bearing tokens (file-local IDs until the driver remaps them).
    pub name_syms: NameSyms,
    /// Lexical and syntax diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// Which [`Node::IN_ERRORED`] nodes match their shape strictly all the same (a record
    /// type whose field is broken), a bit per node: computed on the first accessor read of
    /// one, so they take the strict paths from then on.
    pub(crate) strict_in_errored: std::sync::OnceLock<Box<[u64]>>,
}

impl SyntaxTree {
    /// A tree of these parts.
    pub(crate) fn new(
        tokens: Tokens,
        nodes: Vec<Node>,
        name_syms: NameSyms,
        diagnostics: Vec<Diagnostic>,
    ) -> SyntaxTree {
        let strict_in_errored = std::sync::OnceLock::new();
        SyntaxTree { tokens, nodes, name_syms, diagnostics, strict_in_errored }
    }

    /// The root node.
    pub fn root(&self) -> NodeId {
        NodeId::from_usize(self.nodes.len() - 1)
    }

    /// The node at `id`.
    #[inline]
    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.index()]
    }

    /// The first significant token of `id`, if it has one. A node starts right after the
    /// previous significant token, so only its leading trivia is skipped: O(trivia).
    #[inline]
    pub fn first_significant(&self, id: NodeId) -> Option<u32> {
        let n = self.node(id);
        self.first_significant_in(n.first_token..n.end_token)
    }

    /// The first significant token of `tokens`: not trivia, nor a doc comment (a documented
    /// declaration starts after its doc comment, as in Elm).
    #[inline]
    pub fn first_significant_in(&self, tokens: std::ops::Range<u32>) -> Option<u32> {
        tokens.into_iter().find(|&t| {
            let k = self.tokens.kind[t as usize];
            !k.is_trivia() && k != TokenKind::DocComment
        })
    }

    /// The bytes of `id`, from its first significant token (a leading doc comment skipped)
    /// to its last (trivia skipped); empty at its first token when it has none. A node's place
    /// in diagnostics and spans.
    #[inline]
    pub fn extent(&self, id: NodeId) -> ByteRange {
        let at = |t: u32| self.tokens.start[t as usize];
        match (self.first_significant(id), self.last_significant(id)) {
            (Some(first), Some(last)) => ByteRange::new(at(first), at(last + 1)),
            _ => {
                let first = self.node(id).first_token;
                ByteRange::new(at(first), at(first))
            }
        }
    }

    /// The kind of token `tok`.
    #[inline]
    pub fn token_kind(&self, tok: u32) -> TokenKind {
        self.tokens.kind[tok as usize]
    }

    /// The last significant token of `id`, if it has one. Nodes end at the last token they
    /// consumed, so this is normally `end_token - 1`.
    #[inline]
    pub fn last_significant(&self, id: NodeId) -> Option<u32> {
        let n = self.node(id);
        (n.first_token..n.end_token).rev().find(|&t| !self.tokens.kind[t as usize].is_trivia())
    }

    /// Whether the module's header and imports parsed without error, so its imports can be
    /// resolved and its other declarations analyzed (plan M5, recovery).
    pub fn analyzable(&self) -> bool {
        !self.children_rev(self.root()).any(|c| {
            let n = self.node(c);
            n.errored() && matches!(n.kind, SyntaxKind::ModuleHeader | SyntaxKind::Import)
        })
    }

    /// The children of `id`, last first (outside the crate, nodes are read through `ast`).
    pub(crate) fn children_rev(&self, id: NodeId) -> Children<'_> {
        let first = id.0 + 1 - self.node(id).subtree_size;
        Children { nodes: &self.nodes, first, cur: id.0 }
    }

    /// The children of `id`, in source order.
    pub(crate) fn children(&self, id: NodeId) -> Vec<NodeId> {
        let mut out: Vec<NodeId> = self.children_rev(id).collect();
        out.reverse();
        out
    }

    /// The file reconstructed by concatenating the bytes of every token in order. Because
    /// tokens tile the file (I1), this equals the input (I2).
    pub fn print(&self, src: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(src.len());
        for w in self.tokens.start.windows(2) {
            out.extend_from_slice(&src[w[0] as usize..w[1] as usize]);
        }
        out
    }

    /// Checks I3. Returns the first violation found.
    pub fn verify(&self) -> Result<(), String> {
        let n_tokens = self.tokens.len() as u32;
        let Some(root) = self.nodes.last() else { return Err("no root node".into()) };
        if root.kind != SyntaxKind::File || root.first_token != 0 || root.end_token != n_tokens {
            return Err(format!("root {root:?} does not cover [0, {n_tokens})"));
        }
        if root.subtree_size as usize != self.nodes.len() {
            return Err("root subtree does not cover every node".into());
        }
        for (i, n) in self.nodes.iter().enumerate() {
            if n.subtree_size == 0 || n.subtree_size as usize > i + 1 {
                return Err(format!("node {i} has subtree size {}", n.subtree_size));
            }
            if n.first_token > n.end_token || n.end_token > n_tokens {
                return Err(format!("node {i} has bad range {}..{}", n.first_token, n.end_token));
            }
            if n.kind == SyntaxKind::Missing && n.first_token != n.end_token {
                return Err(format!("missing node {i} is not empty"));
            }
            // Children ordered, disjoint, inside the parent; subtrees nested.
            let mut prev_end = n.first_token;
            let first_desc = i as u32 + 1 - n.subtree_size;
            for c in self.children(NodeId(i as u32)) {
                let cn = self.node(c);
                if cn.first_token < prev_end || cn.end_token > n.end_token {
                    return Err(format!(
                        "child {c:?} of node {i} is out of order or outside its parent"
                    ));
                }
                if c.0 + 1 < first_desc + cn.subtree_size {
                    return Err(format!("child {c:?} subtree escapes node {i}"));
                }
                prev_end = cn.end_token;
            }
        }
        let last = self.children(self.root()).pop();
        if last.map(|c| self.node(c).kind) != Some(SyntaxKind::Eof) {
            return Err("the root's last child is not Eof".into());
        }
        Ok(())
    }
}
