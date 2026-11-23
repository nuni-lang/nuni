//! An independent checker for the typed IR (I7): it verifies that every expression's type
//! agrees with its children's types and the recorded instantiations, without re-running
//! inference. It must not depend on `nuni_sema`, so that a bug in inference cannot hide
//! itself here.
//!
//! **Milestone 1 builds only the signature.** The checking itself is milestone 4; until then
//! [`recheck`] verifies nothing and reports [`RecheckStatus::NotImplemented`].

use std::sync::Arc;

use nuni_ir::{Interface, TypedIr};

/// One inconsistency found in a typed IR.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RecheckError {
    /// What is inconsistent.
    pub message: String,
}

/// What a recheck established.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RecheckStatus {
    /// Every node was checked and is consistent.
    Consistent,
    /// Nothing was checked (milestone 1).
    NotImplemented,
}

/// Verifies `typed` against the interfaces of its dependencies (indexed by `ModuleId`).
pub fn recheck(
    typed: &TypedIr,
    deps: &[Arc<Interface>],
) -> Result<RecheckStatus, Vec<RecheckError>> {
    let _ = (typed, deps);
    Ok(RecheckStatus::NotImplemented)
}
