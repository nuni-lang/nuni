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
- dedup: `nuni_base::on_big_stack`/`STACK_SIZE` replace four copies (driver, harness, sema tests, syntax tests) and two constants; `nuni_base::rng::SplitMix64` replaces three SplitMix copies and the two LCGs in the harness byte-flip tests. The interner's and normtype's sequences are unchanged (same algorithm); the byte-flip tests now try different 500 mutants, which is fine for a no-panic test.
- dedup: `NameSyms::remap` replaces the phase-2 rewrite copied in the driver and the sema tests; the `NO_QUALIFIER` encoding now stays inside `nuni_syntax`.
- dedup: `nuni_parity::user_elm_home` replaces two `$ELM_HOME`/`~/.elm` lookups; `nuni_parity::testing::{oracle_or_skip, m1_fixtures}` replace copies of the plan's skip policy and of the fixture lister in three test files.
- dedup: `nuni_base::line_index::advance_elm_col` is the single Elm column rule; the lexer (incrementally, keeping its cursor: the 100,000-token single-line invariant test still runs in 0.17 s) and `LineIndex::elm_position` both call it, so layout columns and reported positions cannot drift.
- dedup: `RecordPhase` (a variant-for-variant mirror of `nuni_base::Phase`) and its `From` impl are gone; records hold `Option<Phase>` through a small serde adapter over `Phase::as_str`/`parse`. Wire format unchanged; `phases_are_a_closed_set` still rejects `"Syntax"`.
- dedup: canonicalization lowers definition and lambda parameters and bodies through one `function(id, delayed)`. The pattern test was written four times, and the two sites chose the body and its error span differently. Only the unreachable empty-body error span changes, from (0,0) to the node's span.
- dedup: inference types definitions and lambdas through one `function_type`; `expect` poisons both sides once after reporting instead of in each of three arms.
- flatten: `canon::Canon` (the same four fields as `ModuleInput`, copied by `analyze`) is removed; `canonicalize` takes `&ModuleInput`, so the architecture's later `ModuleInput` fields reach it without another copy.
- simplify: `nuni_elm_project::load_with_paths` returns each module's relative path. `run` no longer reads and parses `elm.json` a second time, nor rebuilds paths by probing source directories with a silent fallback. Paths keep the `src/A/B.elm` form, so oracle cache keys are unchanged.
- test (before restructuring): `a_header_naming_another_module_is_a_syntax_error_at_the_name` pins the MODULE_NAME_MISMATCH span; passes on the old code.
- simplify: the driver's `Slot.tree` is owned outright, no longer an always-`Some` `Option` unwrapped later. `header_name` returns a real `Span` in the module's file instead of a placeholder `FileId(0)` that the caller rebuilt. The parser's unsupported-keyword set is matched once for both the code and the message (same commit).
- polish: seven unnecessary path qualifications removed (`size_of` is in the prelude, imported names); `conformance.rs` now has its code first and one test module last (the runner and spec coverage had been appended after a test module), and its module doc says it covers all three.
- recorded, not done (direction question, see below): `nuni dump` takes the module name from the first text line starting `module `, while the driver reads the CST header.

### Deferred to full pass
- None beyond the direction question.

### Direction questions
- D1: `nuni dump` should read the module name the way the driver does (from the CST header) instead of scanning text lines; a block-comment line starting with `module X` gives a spurious Syntax rejection in `dump` today. Doing so needs a small driver API addition (a "name the module from its header" option or an exported `header_name`). Recommendation: revisit with single-file and project loading in M3. **User decision (2026-11-23): do it in M3.**
- review fix (B1): `#[serde(default, with = "phase_name")]` restores reading a record without a `phase` key as `None`, which the adapter had silently turned into an error; pinned by a test that fails without `default`. The harness's re-export of `on_big_stack` is dropped: every caller names `nuni_base::on_big_stack`, as the conventions say.

### Result
After (HEAD): lines per crate nuni 366, nuni_base 1210, nuni_driver 420, nuni_elm_project 373, nuni_ir 504, nuni_parity 4908, nuni_recheck 36, nuni_sema 1444, nuni_syntax 1688 — total 10949 (from 10,999; the new tests and the
shared helpers are included). Warnings: 0 compiler, 0 clippy, 0 strict lints (was 1 unused
dependency + 5 unnecessary qualifications). Dependency edges: 3 fewer.
Full gate: 115 tests pass, 0 fail, with `NUNI_REQUIRE_ORACLE=1`; no fuzz targets exist yet
(M2 adds cargo-fuzz). Review: one blocker found and fixed (above).

## milestone mode — milestone 2 (scope: `git diff milestone-1..HEAD`, plus what it made dead)

### Baseline (32b7593)
Full suite green with the oracle (35 test binaries), conformance 101/101, `corpus check` and
`negative check` 100%, clippy `-D warnings` clean. Rust files changed since milestone-1: 40,
15,865 lines (the largest: lex/mod.rs 1,178 — unicode_tables.rs 1,800 is generated —
corpus/mod.rs 1,051, oracle.rs 1,035, canon.rs 621, parse/mod.rs 580, expr.rs 577,
run.rs 575, negative.rs 566). Cargo.lock: 811 lines. Strict lints (`unused_crate_dependencies`,
`unreachable_pub`, `unused_qualifications`, `unused_lifetimes`): 7 unnecessary qualifications
(6 in syntax tests, 1 in corpus/mod.rs), 3 unreachable `pub` items (the generated
unicode_tables.rs), no unused dependency. Benchmarks: docs/perf-log.md (M2 CP5–CP8).
