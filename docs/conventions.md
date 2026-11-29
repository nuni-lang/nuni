# Conventions

Rules the plans don't spell out; `docs/architecture.md` wins over this file.

## Crates and dependencies
- Crate graph as in the architecture (`tests/crate_graph.rs`); only `nuni_parity` uses external
  crates (`cargo add`; dev-dependencies are fine). The pinned nightly; each `#![feature]`
  names its reason.

## Safety and panics
- `unsafe_code` is denied workspace-wide. Only `nuni_base` and `nuni_syntax::lex` may opt out,
  module by module, with a `// SAFETY:` comment on every block and Miri coverage.
- Library code never panics on user input; panics are for broken invariants, caught per
  module by the driver (`Internal` verdict; every profile keeps `panic = "unwind"`).
- Deep recursion is bounded: CST nesting ≤ 512 and type-term depth ≤ 10,000, giving `Limit`
  diagnostics; spines (calls of operator chains, arrow chains, `::` patterns) are walked from
  an explicit stack (`Infer::expr`), never by hopping stacks. Such work runs inside
  `nuni_base::on_big_stack` (64 MiB); never spawn such threads by hand.
- Walks over unified types carry visit marks (DAGs: `new_walk`/`visited`); what a message
  prints is bounded in nodes and bytes (`display_type_within`), its work charged (I5).

## Errors and diagnostics
- User-facing problems are `nuni_base::Diagnostic`s with a stable `nuni_base::codes` code;
  a code number never changes meaning.
- Harness and IO errors are `Result<_, String>` or a small enum, printed with a non-zero
  exit. A parity exception is a `parity/ledger.toml` entry with a test; checks print firings.

## Data
- Data lives in flat arrays addressed by `u32` newtype IDs (`newtype_index!`), not pointer
  trees; variable-length children go in a shared `extra` array as `(start, len)`.
- Outside `nuni_syntax`, read the CST through `nuni_syntax::ast` views, not `children()`;
  parser loops repeat through `Parser::repeat` (it stops when nothing was consumed).
- Canonicalization allocates nothing per node it can avoid: own tokens through `own_token` /
  `own_tokens_rev`, child lists through the `kids`/`give` pool (`nuni_canon/src/lib.rs`).
- Spans are byte offsets. Convert to lines and columns only at the output edge, through
  `LineIndex`; the Elm column rule lives only in `nuni_base::line_index::advance_elm_col`.
- Never let the numeric order of `Symbol`s reach output (I12): sort user-visible lists by
  string. Recheck shares no code with inference (I7) beyond `nuni_ir`'s layout readers
  (`unalias`, `let_groups`); HIR children: `nuni_suite::extract::expr_children`.

## Documentation
- Every module opens with a `//!` comment: what it does, its algorithm, a citation (paper,
  book, or elm/compiler 0.19.1 `file:line`). Public items have docs; comments say *why*.

## Tests
- Unit tests in `#[cfg(test)] mod tests`, cross-crate ones in `crates/<crate>/tests/`; then
  `tests/{parity-fixtures,conformance,bank}/`. A bug's test carries `regress: <ref>`.
- Every test must be able to fail: break the code it covers once and watch it go red.
  Expected values come from an independent source (a table, the oracle, a hand calculation),
  never from the code under test.
- Oracle and corpus tests start from `nuni_parity::testing::{oracle_or_skip,
  corpus_members_or_skip}` (a visible skip; `NUNI_REQUIRE_ORACLE=1` makes it a failure).
- Seeded randomness: `nuni_base::rng::SplitMix64`. Harness writes: `write_atomic` (a file),
  `stage_then_publish` (a directory); folds: `run::Tally`.

## Naming and style
- `rustfmt`; `cargo clippy --workspace --all-targets -- -D warnings` clean; methods of a
  `pub(crate)` type are `pub(crate)` (`-W unreachable_pub` flags only generated tables).
- IDs end in `Id`; constructors `new`/`from_*` (no `Default` that differs from `new`);
  fallible conversions `try_*` or `Option`. Scripted edits assert one match per target.
