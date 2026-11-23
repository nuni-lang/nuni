# Conventions

Rules for code in this repository that the plans don't spell out. The architecture plan
(`docs/architecture.md`) wins over this file.

## Crates and dependencies
- Crate graph as in the architecture's Components table (enforced by `tests/crate_graph.rs`).
- Only `nuni_parity` uses external crates (add with `cargo add`); dev-dependencies are allowed.
- Toolchain: the pinned nightly; a `#![feature]` names its reason next to it.

## Safety and panics
- `unsafe_code` is denied workspace-wide. Only `nuni_base` and `nuni_syntax::lex` may opt out,
  module by module, with a `// SAFETY:` comment on every block and Miri coverage.
- Library code never panics on user input. Panics are for broken internal invariants only,
  and the driver catches them per module (`Internal` verdict). Every profile keeps
  `panic = "unwind"`.
- Deep recursion is bounded: CST nesting ≤ 512 and type-term depth ≤ 10,000, giving `Limit`
  diagnostics. Work that parses, analyzes, decodes or prints types runs inside
  `nuni_base::on_big_stack` (64 MiB); never spawn such threads by hand.
- Walks over types built by unification carry visit marks: those types are DAGs, and a tree
  walk is exponential (`nuni_sema::infer`, `new_walk`/`visited`). Printers cap expansion.

## Errors and diagnostics
- User-facing problems are `nuni_base::Diagnostic` values with a stable `DiagCode` from
  `nuni_base::codes`. Never reuse a code number for a different meaning.
- Harness and IO errors use plain `Result<_, String>` or a small error enum per module; the
  binaries print them and exit non-zero.

## Data
- Store data in flat arrays addressed by `u32` newtype IDs (`newtype_index!`), not in pointer
  trees. Variable-length children go in a shared `extra` array as `(start, len)`.
- Spans are byte offsets. Convert to lines and columns only at the output edge, through
  `LineIndex`; the Elm column rule lives only in `nuni_base::line_index::advance_elm_col`.
- Never let the numeric order of `Symbol`s reach output (I12): sort user-visible lists by
  string.

## Documentation
- Every module opens with a `//!` comment saying what it does and which algorithm it uses,
  with a citation (paper, book, or `file:line` in elm/compiler 0.19.1 for Elm behavior).
- Every public item has a doc comment. Keep comments about *why*; the code says *what*.

## Tests
- Unit tests live next to the code (`#[cfg(test)] mod tests`). Cross-crate tests live in
  `crates/<crate>/tests/`.
- Parity fixtures live in `tests/parity-fixtures/`, conformance tests in `tests/conformance/`.
- Every test must be able to fail: break the code it covers once and watch it go red.
  Expected values come from an independent source (a table, the oracle, a hand calculation),
  never from the code under test.
- Oracle tests get their oracle from `nuni_parity::testing::oracle_or_skip` (skips only off
  Linux x86-64; `NUNI_REQUIRE_ORACLE=1` turns a skip into a failure).
- Seeded randomness in tests and generators uses `nuni_base::rng::SplitMix64`.
- Persistent harness writes stage beside the destination and `rename` (`oracle::publish`).

## Naming and style
- `rustfmt` with the repository's `rustfmt.toml`; `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- Types `UpperCamelCase`, IDs end in `Id`, constructors are `new`/`from_*`, fallible
  conversions are `try_*` or return `Option`.
- Scripted edits (sed/Python) must assert that each target text matched exactly once:
  `rustfmt` rewraps lines, and a silent miss has already shipped stale code twice.
