//! nuni's own test suite (architecture D20): what outlives the parity harness. Test headers
//! and the runner that checks nuni against them with no oracle, the test-project loader over
//! the vendored prelude (`tests/prelude/`), the normalized types, instance check and
//! extraction that headers and the harness compare in, and the mutation operators.
//!
//! It must not use `nuni_elm_project`, dependency solving or `ELM_HOME`; `nuni_parity` may
//! depend on it, never the reverse.

pub mod adversarial;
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
