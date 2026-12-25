//! Lexer, lossless CST and error-recovering parser for nuni's Elm-syntax source.
//!
//! This crate knows no names, types or other modules, so the future formatter can depend on
//! it alone. Its contract (architecture plan, Interfaces): [`SourceText::new`] bounds the
//! input's size; [`lex`] produces [`Tokens`]; [`parse`] produces a [`SyntaxTree`] that always
//! covers every byte and carries its own diagnostics; [`SyntaxTree::print`] reproduces the
//! input exactly.

pub mod ast;
pub mod cst;
pub mod dump;
pub mod lex;
mod messages;
pub mod parse;
pub mod shape;
pub mod unicode;
pub mod walk;

pub use cst::{Node, NodeId, SyntaxKind, SyntaxTree};
pub use lex::{COL_MASK, Lexed, NO_QUALIFIER, NameSyms, POS_ADJACENT, TokenKind, Tokens, lex};
pub use parse::{MAX_DEPTH, ParseOptions, parse};
pub use walk::{Event, Walk};

/// The input is 4 GiB or larger: offsets are `u32`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TooLarge;

impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(messages::FILE_TOO_LARGE.text())
    }
}

impl std::error::Error for TooLarge {}

/// One source file's bytes, under 4 GiB (offsets are `u32`). The text need not be UTF-8, and
/// may contain NUL bytes, which the lexer treats as content.
#[derive(Clone, Debug)]
pub struct SourceText {
    buf: Box<[u8]>,
}

impl SourceText {
    /// Wraps `bytes`, refusing inputs of 4 GiB or more.
    pub fn new(bytes: Vec<u8>) -> Result<SourceText, TooLarge> {
        if bytes.len() >= u32::MAX as usize {
            return Err(TooLarge);
        }
        Ok(SourceText { buf: bytes.into_boxed_slice() })
    }

    /// The text.
    #[inline]
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// The length in bytes.
    #[inline]
    pub fn len(&self) -> u32 {
        self.buf.len() as u32
    }

    /// Whether the text is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}
