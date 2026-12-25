# CLAUDE.md

nuni: a language with Elm's syntax and types, compiled to native C, in Rust. Start every session by reading `docs/status.md`,
then `docs/design.md`, whose first section is what the owner has settled.

## Machine limits (this is the owner's desktop; an uncapped run crashed it)
- Wrap every build, test, benchmark or binary run:
  `systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0 timeout <secs> nice -n 19 ionice -c 3 <cmd>`
  (benchmarks: drop `nice`/`ionice`, keep the scope and the timeout).
- At most `-j 4` and `--test-threads=4`. No measurements while something heavy runs.
- `/tmp` is RAM: no large outputs there.
- Never delete anything under `~/.cache/nuni`: besides what the compiler keeps there, it has hours of oracle builds.

## Working agreements
- Run tests with `--profile gate`: `--release` leaves out the checks between passes.
- The library and the runtime are embedded: build `nuni` again after a change in `library/` or `runtime/`.
- Never `cargo fmt --all`. The text of diagnostics is only in the `messages.rs` files.
- Commit locally when the owner agrees; push only when the owner asks.
- What was measured goes to `docs/perf-log.md`, what was annoying in a real program to `docs/friction.md`.
