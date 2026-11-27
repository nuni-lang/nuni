//! Running deep work on a big stack.
//!
//! Parsing, inference and the harness's type decoders recurse, with their depth bounded by
//! explicit limits (CST nesting 512, type-term depth 10,000; architecture I5). Those limits
//! are sized for a 64 MiB stack, so every thread that does such work is spawned with one
//! (`docs/conventions.md`). Expression nesting has no syntactic limit (an operator chain is
//! one nested call per term): inference moves to a fresh such stack every 20,000 levels.

/// The stack size of threads that parse, analyze, decode or print types.
pub const STACK_SIZE: usize = 64 << 20;

/// Runs `f` on a fresh thread with a [`STACK_SIZE`] stack and returns its result. A panic in
/// `f` resumes on the caller.
pub fn on_big_stack<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|s| {
        let handle = std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn_scoped(s, f)
            .expect("spawning a 64 MiB-stack thread");
        match handle.join() {
            Ok(v) => v,
            Err(panic) => std::panic::resume_unwind(panic),
        }
    })
}
