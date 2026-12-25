//! Foundations shared by every nuni crate: byte spans, file and module IDs, diagnostics and
//! the phase order, the line index, the deterministic symbol interner, a fast hasher, typed
//! index vectors and the strongly connected components every graph walk shares.
//!
//! This crate knows no syntax. Everything here is small, `std`-only and allocation-light.

pub mod diag;
pub mod graph;
pub mod flat;
pub mod hash;
pub mod index;
pub mod interner;
pub mod line_index;
pub mod rng;
pub mod similar;
pub mod span;
pub mod stack;

pub use diag::{DiagCode, DiagKind, Diagnostic, Explained, Fix, Phase, codes};
pub use index::{Idx, IndexVec};
pub use flat::{Packed, Range, Texts};
pub use interner::{Interner, LocalInterner, LocalSym, NO_NAME, Remap, Symbol};
pub use line_index::{ElmPosition, LineIndex};
pub use span::{ByteRange, FileId, ModuleId, Span};
pub use stack::{STACK_SIZE, on_big_stack};

/// The deepest type term a phase builds below a root it converts (architecture I5): a node
/// this many edges or more below it is cut, with a `Limit`. It bounds what each conversion
/// builds, not every path through a frozen type: freeze shares a node wherever it recurs, so
/// an accepted module can hold a longer path (recheck's doubling test: 12,288). Inference,
/// the type builder, display and the harness's `.elmi` decoder share it; recheck has no depth.
pub const MAX_TYPE_DEPTH: u32 = 10_000;

/// The message of a `TYPE_DEPTH_LIMIT` at a type nested past [`MAX_TYPE_DEPTH`].
pub const TYPE_DEPTH_MESSAGE: &str = "this type is nested more than 10,000 levels deep";
