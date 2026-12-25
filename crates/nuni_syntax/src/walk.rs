//! The one generic traversal of a CST: every node entered and exited, and every token between,
//! in source order.
//!
//! Nodes are stored in postorder and children are reached last first, so a source-order walk
//! keeps what is still to come on a stack: entering a node pushes its exit, then its children
//! and the token runs between them, last first. The stack holds the open siblings along the
//! current path, reused across the walk: nothing is allocated per node, and no recursion
//! limits the depth.

use crate::ast::Syntax;
use crate::cst::{NodeId, SyntaxTree};

/// One step of a [`Walk`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    /// A node begins: its own tokens and children follow, then its [`Event::Exit`].
    Enter(NodeId),
    /// A token of the innermost open node (trivia included), by token index.
    Token(u32),
    /// A node ends.
    Exit(NodeId),
}

/// What is still to come.
#[derive(Clone, Copy, Debug)]
enum Pending {
    Enter(NodeId),
    /// The tokens `start..end`, the node's own.
    Tokens(u32, u32),
    Exit(NodeId),
}

/// A source-order walk over a subtree: [`Event`]s whose tokens concatenate to the subtree's
/// text (for the root, [`SyntaxTree::print`]). An empty node (a `Missing`) comes before a
/// token at the same position.
#[derive(Clone, Debug)]
pub struct Walk<'t> {
    tree: &'t SyntaxTree,
    stack: Vec<Pending>,
}

impl<'t> Walk<'t> {
    fn new(tree: &'t SyntaxTree, id: NodeId) -> Self {
        Walk { tree, stack: vec![Pending::Enter(id)] }
    }
}

impl Iterator for Walk<'_> {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        match self.stack.pop()? {
            Pending::Enter(id) => {
                let tree = self.tree;
                let node = tree.node(id);
                self.stack.push(Pending::Exit(id));
                let mut cursor = node.end_token;
                for c in Syntax::new(tree, id).children_rev() {
                    let child = tree.node(c);
                    if child.end_token < cursor {
                        self.stack.push(Pending::Tokens(child.end_token, cursor));
                    }
                    self.stack.push(Pending::Enter(c));
                    cursor = child.first_token;
                }
                if node.first_token < cursor {
                    self.stack.push(Pending::Tokens(node.first_token, cursor));
                }
                Some(Event::Enter(id))
            }
            Pending::Tokens(start, end) => {
                if start + 1 < end {
                    self.stack.push(Pending::Tokens(start + 1, end));
                }
                Some(Event::Token(start))
            }
            Pending::Exit(id) => Some(Event::Exit(id)),
        }
    }
}

impl SyntaxTree {
    /// Walks the whole tree in source order.
    pub fn walk(&self) -> Walk<'_> {
        Walk::new(self, self.root())
    }
}

impl<'t> Syntax<'t> {
    /// Walks this node's subtree in source order.
    pub fn walk(self) -> Walk<'t> {
        Walk::new(self.tree(), self.id())
    }
}
