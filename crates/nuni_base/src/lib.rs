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
