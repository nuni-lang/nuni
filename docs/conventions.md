# Conventions

Rules the plans don't spell out; `docs/architecture.md` wins over this file.
## Crates and dependencies
- Crate graph as in the architecture (`tests/crate_graph.rs`); only `nuni_parity` uses external
  crates (`cargo add`; dev-dependencies are fine). Pinned nightly; each `#![feature]` says why.
- The driver: one record per module (`module.rs`), its policy only in `decide.rs`, one analysis
  path (`Module::analyze`), pools on `pool.rs`, reports from `listing`; outsiders use `Session`.

## Safety and panics
- `unsafe_code` is denied workspace-wide. Only `nuni_base` and `nuni_syntax::lex` may opt out,
  module by module, with a `// SAFETY:` comment on every block and Miri coverage.
- Library code never panics on user input; panics are for broken invariants, caught per
  module by the driver (`Internal` verdict; every profile keeps `panic = "unwind"`).
- Deep recursion is bounded: CST nesting ≤ 512, type-term depth below `MAX_TYPE_DEPTH`
  (`Limit` diagnostics); spines (operator, arrow, `::` chains) are walked from an explicit
  stack (`Infer::expr`), inside `nuni_base::on_big_stack` (64 MiB), never by hand-made threads.
- Type walks carry visit marks (`new_walk`/`visited`); printed types are bounded
  (`display_type_within`, I5).

## Errors and diagnostics
- User-facing problems are `Diagnostic`s with a stable `codes` code (never re-meant). Harness
  and IO errors are `Result<_, String>` or a small enum, printed with a non-zero exit (0 clean,
  1 a difference, 2 cannot judge; never a skip). Parity exceptions are ledger entries with a test.

## Data
- Flat arrays addressed by `u32` newtype IDs, not pointer trees; variable-length children in
  `Hir`'s private `extra`, as a `Range<T>` read through `Hir::ids`, `at` and `pairs`
  (`nuni_ir/src/hir.rs`). Strongly connected components: `nuni_base::graph::sccs` only.
- Read the CST through `nuni_syntax::ast` views: an accessor is a named item of
  `shape::SHAPES` (`items!`); lists come through `*_into` (a caller's `Vec`) or `*_rev`.
- The parser builds grammar shapes from `parse/mod.rs`'s combinators (`comma_list`, `joined`,
  `aligned_block`, …), a missing token only via `expect`/`expect_word`, loops via `repeat`.
- Spans are byte offsets (`Span`; `ByteRange` where the file is known, as in a HIR), turned
  into lines and columns only at the output edge (`LineIndex`; Elm's rule: `advance_elm_col`).
- Never let the numeric order of `Symbol`s reach output (I12): sort user-visible lists by
  string. Recheck shares no code with inference (I7) but `nuni_ir`'s layout readers (`unalias`,
  the range readers, `let_groups`); HIR children: `nuni_suite::extract::expr_children`.

## Documentation
- Every module opens with a `//!` comment: what it does, its algorithm, a citation (paper, book,
  elm/compiler 0.19.1 `file:line`). Public items have docs; comments say *why*. A kept
  optimization is named in `docs/perf-log.md` with its measurement.

## Tests
- Unit tests in `mod tests`, cross-crate ones in `crates/<crate>/tests/`, then `tests/`; a bug's
  test carries `regress: <ref>`. Every test can fail (break its code once, watch it go red);
  expected values come from an independent source (a table, the oracle, a hand calculation).
- Oracle and corpus tests start from `nuni_parity::testing::{oracle_or_skip, corpus_or_skip}`
  (a visible skip; `NUNI_REQUIRE_ORACLE=1` fails it).
- Randomness: `nuni_base::rng::SplitMix64`; harness writes `write_atomic`/`stage_then_publish`;
  folds `run::Tally`. A re-plant's test runs `nuni_driver::check` on text (`tests/regressions.rs`).
- A commit changes the self-snapshot's recorder or nuni's behaviour, never both; an intended
  output change re-records the baseline in its own commit (D21, `README.md`).

## Naming and style
- `rustfmt`; `cargo clippy --workspace --all-targets -- -D warnings` clean; methods of a
  `pub(crate)` type are `pub(crate)` (`-W unreachable_pub` flags only generated tables).
- IDs end in `Id`; constructors `new`/`from_*` (no `Default` that differs from `new`);
  fallible conversions `try_*` or `Option`. Scripted edits assert one match per target.
