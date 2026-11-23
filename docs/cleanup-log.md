# Cleanup log

## milestone mode — milestone 1 (no previous tag: whole codebase)

### Baseline (4538af5)
Lines of Rust per crate (src + tests): nuni 366, nuni_base 1139, nuni_driver 422,
nuni_elm_project 361, nuni_ir 504, nuni_parity 4952, nuni_recheck 36, nuni_sema 1498,
nuni_syntax 1725 — total 10,999.
Dependencies: frontend crates use workspace crates only; nuni_parity has 12 (6 workspace,
serde, serde_json, ureq, flate2, sha2, plus nuni_elm_project).
Warnings: 0 compiler, 0 clippy (`-D warnings`). Strict lints (`unused_crate_dependencies`,
`unreachable_pub`, `unused_qualifications`, `unused_lifetimes`, `dead_code`): 1 unused
dependency (nuni_parity → nuni_recheck), 5 unnecessary qualifications.
Benchmarks: none recorded yet (no docs/perf-log.md); M1 has no gated workloads.

### Changes
- delete: `Tokens::comments` removed (only written; grep over all targets shows no reader; `LineIndex` reads `cr_ranges`). `LineIndex`'s field and docs renamed to `cr_ranges` to say what it holds.
- delete: dependency edges `nuni`→`nuni_sema` and `nuni_parity`→`nuni_recheck` (no path use; `unused_crate_dependencies` and grep), and `nuni_driver`'s dev-dependency on `nuni_ir` (duplicate of a normal one). M4 re-adds the recheck edge when the harness uses it.
- delete: `LineIndex::line_count` and `TokenKind::is_trivia` (no callers in any target); `NType::renormalize`/`to_raw` moved into normtype's test module, their only user.
