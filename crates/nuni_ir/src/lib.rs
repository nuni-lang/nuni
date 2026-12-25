//! Data definitions shared by canonicalization, types, recheck and the future backend: the
//! canonical HIR, the hash-consed type table, schemes, the typed IR, and module interfaces.
//!
//! Everything here is plain data in flat arrays addressed by `u32` IDs (data-oriented
//! design; architecture: Data formats & layout). Variable-length children live in a shared
//! `extra` array as `(start, len)` ranges. This crate holds no algorithms beyond construction
//! and traversal: canonicalization lives in `nuni_canon`, inference in `nuni_types`,
//! verification in `nuni_recheck`.

use nuni_base::newtype_index;
pub use nuni_base::{NO_NAME, Packed, Range, Texts};

pub mod builder;
mod display;
pub mod elm_compat;
mod hir;
mod interface;
pub mod literal;
mod typed;
mod types;

pub use display::*;
pub use hir::*;
pub use interface::*;
pub use typed::*;
pub use types::*;

newtype_index!(
    /// An expression in a module's HIR.
    pub struct ExprId;
);
newtype_index!(
    /// A pattern in a module's HIR.
    pub struct PatId;
);
newtype_index!(
    /// A type annotation node in a module's HIR.
    pub struct AnnId;
);
newtype_index!(
    /// An expression literal's value in a module's HIR: an `Int`'s in [`Hir::lit_ints`], a
    /// `Float`'s, `String`'s or `Char`'s in [`Hir::lit_texts`].
    pub struct LitId;
);
newtype_index!(
    /// A local variable (a parameter or lambda binder), per module.
    pub struct LocalId;
);
newtype_index!(
    /// A top-level definition, per module, in source order.
    pub struct DefIndex;
);
newtype_index!(
    /// A type in a [`TypeTable`].
    pub struct TypeId;
);
