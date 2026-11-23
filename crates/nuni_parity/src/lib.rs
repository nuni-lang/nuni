//! The parity harness: everything needed to compare nuni with the official Elm compiler.
//!
//! This crate is a binary with an internal library so that its integration tests can reach
//! the modules. Nothing outside this crate may depend on it.

pub mod conformance;
pub mod docscheck;
pub mod elmbin;
pub mod normtype;
pub mod nuni_side;
pub mod oracle;
pub mod phase;
pub mod record;
pub mod run;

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

/// The directory of an installed package in the user's Elm cache
/// (`$ELM_HOME/0.19.1/packages/…`, `ELM_HOME` defaulting to `~/.elm`), if it holds
/// `artifacts.dat` and `docs.json`.
pub fn elm_package_dir(author: &str, project: &str, version: &str) -> Option<std::path::PathBuf> {
    let home = std::env::var_os("ELM_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".elm")))?;
    let dir = home.join("0.19.1/packages").join(author).join(project).join(version);
    (dir.join("artifacts.dat").exists() && dir.join("docs.json").exists()).then_some(dir)
}
