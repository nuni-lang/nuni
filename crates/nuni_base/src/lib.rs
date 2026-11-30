//! Foundations shared by every nuni crate: byte spans, file and module IDs, diagnostics and
//! the phase order, the line index, the deterministic symbol interner, a fast hasher, typed
//! index vectors and the strongly connected components every graph walk shares.
//!
//! This crate knows no syntax. Everything here is small, `std`-only and allocation-light.

pub mod diag;
pub mod graph;
pub mod hash;
pub mod index;
pub mod interner;
pub mod line_index;
pub mod rng;
pub mod span;
pub mod stack;

pub use diag::{DiagCode, DiagKind, Diagnostic, Phase, codes};
pub use index::{Idx, IndexVec};
pub use interner::{Interner, LocalInterner, LocalSym, Remap, Symbol};
pub use line_index::{ElmPosition, LineIndex};
pub use span::{ByteRange, FileId, ModuleId, Span};
pub use stack::{STACK_SIZE, on_big_stack};

/// The deepest type term any phase builds or reads (architecture I5): a node this many edges
/// or more from its type's root is cut, with a `Limit`. Inference, the type builder, recheck,
/// display and the harness's `.elmi` decoder share it.
pub const MAX_TYPE_DEPTH: u32 = 10_000;

/// The message of a `TYPE_DEPTH_LIMIT` at a type nested past [`MAX_TYPE_DEPTH`].
pub const TYPE_DEPTH_MESSAGE: &str = "this type is nested more than 10,000 levels deep";
