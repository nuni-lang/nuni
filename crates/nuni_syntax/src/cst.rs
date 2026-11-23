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

use nuni_base::{Diagnostic, Idx, newtype_index};

use crate::lex::{NameSyms, TokenKind, Tokens};

newtype_index!(
    /// A node in a [`SyntaxTree`].
    pub struct NodeId;
);

/// The kind of a CST node.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(u16)]
pub enum SyntaxKind {
    /// The whole file.
    File,
    /// `module M exposing (…)`.
    ModuleHeader,
    /// The module name in a header.
    ModuleName,
    /// `exposing (…)`.
    Exposing,
    /// `(..)` in an exposing list.
    ExposeAll,
    /// One name in an exposing list.
    ExposedName,
    /// `name : type`.
    Annotation,
    /// `name p … = expr`.
    ValueDecl,
    /// A variable pattern.
    PVar,
    /// `_`.
    PAnything,
    /// A literal expression.
    ELiteral,
    /// A variable reference.
    EVar,
    /// `\p … -> e`.
    ELambda,
    /// `f a b`.
    ECall,
    /// `(e)`.
    EParen,
    /// A type variable.
    TVar,
    /// A named type.
    TCon,
    /// `a -> b`.
    TArrow,
    /// `(t)`.
    TParen,
    /// Skipped tokens.
    Error,
    /// A required child that is absent (empty range).
    Missing,
    /// The end of the file, owning trailing trivia.
    Eof,
}

/// One CST node: 16 bytes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Node {
    /// The kind.
    pub kind: SyntaxKind,
    /// Reserved.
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
}

impl SyntaxTree {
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
    pub fn first_significant(&self, id: NodeId) -> Option<u32> {
        let n = self.node(id);
        // A documented declaration starts after its doc comment, as in Elm.
        (n.first_token..n.end_token).find(|&t| {
            let k = self.tokens.kind[t as usize];
            !k.is_trivia() && k != TokenKind::DocComment
        })
    }

    /// The last significant token of `id`, if it has one. Nodes end at the last token they
    /// consumed, so this is normally `end_token - 1`.
    pub fn last_significant(&self, id: NodeId) -> Option<u32> {
        let n = self.node(id);
        (n.first_token..n.end_token).rev().find(|&t| !self.tokens.kind[t as usize].is_trivia())
    }

    /// The children of `id`, in source order.
    pub fn children(&self, id: NodeId) -> Vec<NodeId> {
        let n = self.node(id);
        let first = id.0 + 1 - n.subtree_size;
        let mut out = Vec::new();
        let mut c = id.0;
        while c > first {
            let child = c - 1;
            out.push(NodeId(child));
            c = child + 1 - self.nodes[child as usize].subtree_size;
        }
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
