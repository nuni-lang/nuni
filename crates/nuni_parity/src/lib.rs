//! The parity harness: everything needed to compare nuni with the official Elm compiler.
//!
//! This crate is a binary with an internal library so that its integration tests can reach
//! the modules. Nothing outside this crate may depend on it.

pub mod docscheck;
pub mod elmbin;
pub mod normtype;
pub mod record;

/// The stack size for threads that decode, normalize or print types, or parse and analyze
/// source (`docs/conventions.md`: bounded recursion on a 64 MiB stack).
pub const BIG_STACK: usize = 64 << 20;

/// Runs `f` on a fresh thread with a [`BIG_STACK`]-byte stack and returns its result. A panic
/// in `f` is resumed on the caller.
pub fn on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let handle = std::thread::Builder::new()
            .stack_size(BIG_STACK)
            .spawn_scoped(s, f)
            .expect("spawning a 64 MiB-stack thread");
        match handle.join() {
            Ok(v) => v,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}

/// Whether oracle-backed tests must run rather than skip (`NUNI_REQUIRE_ORACLE=1`).
pub fn oracle_required_env() -> bool {
    std::env::var_os("NUNI_REQUIRE_ORACLE").is_some_and(|v| v == "1")
}
