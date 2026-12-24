//! elmx's own test suite (architecture D20): what outlives the parity harness. Test headers
//! and the runner that checks elmx against them with no oracle, the test-project loader over
//! the vendored prelude (`tests/prelude/`), the normalized types, instance check and
//! extraction that headers and the harness compare in, the mutation operators, and the
//! backend on test projects.
//!
//! It never solves dependencies or reads `ELM_HOME`: `elmx_elm_project` gives it only elmx's
//! own elm/core.

pub mod adversarial;
pub mod backend;
pub mod bank;
pub mod extract;
pub mod header;
pub mod instance;
pub mod invariants;
mod json;
pub mod load;
pub mod mutate;
pub mod normtype;
pub mod runner;
pub mod snapshot;
