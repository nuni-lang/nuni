//! nuni's own test suite: test headers
//! and the runner that checks nuni against them with no oracle, the test-project loader, the
//! normalized types, instance check and extraction that headers compare in, the mutation operators, and the
//! backend on test projects.

pub mod adversarial;
pub mod backend;
pub mod bank;
pub mod extract;
pub mod header;
pub mod instance;
pub mod invariants;
pub mod load;
pub mod mutate;
pub mod normtype;
pub mod runner;
pub mod snapshot;
