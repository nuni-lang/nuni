//! The backend's Core IR and its passes (`language.md` Part II): a checked program's typed IRs are
//! lowered to Core ([`lower`], with decision trees from [`matchcomp`]), checked ([`check`],
//! B-I1), searched from roots for what runs and in which order ([`reach`]), and run by an
//! interpreter ([`eval`]), the reference the compiled program is compared with.
//!
//! This crate reads the typed IR and interfaces only (`elmx_ir`): never syntax, canonicalization
//! or inference, so a frontend bug cannot hide itself here.

mod check;
pub mod class;
mod codec;
mod eval;
#[cfg(test)]
mod fixture;
pub mod float;
mod ir;
pub mod layout;
mod lower;
mod matchcomp;
mod prim;
mod reach;
pub mod shape;
mod termination;
mod trap;
mod types;

pub use check::{IrError, check, check_monomorphic};
pub use class::{Base, ClassId, Head, MethodId};
pub use eval::{Limits, eval, eval_with};
pub use ir::*;
pub use layout::{Layout, LayoutError, LayoutId, Layouts};
pub use lower::{CONS, EQ, FALSE, GT, JUST, LT, Module, NIL, NOTHING, TRUE, lower};
pub use prim::{PRIMS, Prim, PrimInfo, PrimType};
pub use reach::{Reach, reach};
pub use shape::{Flat, Object, Shapes};
pub use termination::termination;
pub use trap::{Outcome, Trap};
pub use types::{Type, TypeId, Types, Union, UnionId};
