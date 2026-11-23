# Conventions

Rules for code in this repository that the plans don't spell out. The architecture plan
(`docs/architecture.md`) wins over this file.

## Crates and dependencies
- Crate graph: as in the architecture plan's Components table. Never add an edge it forbids.
  In particular, `nuni_recheck` depends only on `nuni_base` and `nuni_ir`, and nothing
  depends on `nuni_parity` or the `nuni` binary.
- Frontend crates (`nuni_base` … `nuni_driver`), `nuni_elm_project` and `nuni` use `std`
  only. Dev-dependencies are allowed everywhere. `nuni_parity` may use crates; add them with
  `cargo add`.
- Toolchain: the pinned nightly in `rust-toolchain.toml`. Feature gates are allowed where they
  earn their place (`portable_simd`); name the reason next to the `#![feature]`.

## Safety and panics
- `unsafe_code` is denied workspace-wide. Only `nuni_base` and `nuni_syntax::lex` may opt out,
  module by module, with a `// SAFETY:` comment on every block and Miri coverage.
- Library code never panics on user input. Panics are for broken internal invariants only,
  and the driver catches them per module (`Internal` verdict). Every profile keeps
  `panic = "unwind"`.
- Deep recursion is bounded: CST nesting ≤ 512 and type-term depth ≤ 10,000, giving `Limit`
  diagnostics. Work that parses or analyzes runs on a thread spawned with a 64 MiB stack.

## Errors and diagnostics
- User-facing problems are `nuni_base::Diagnostic` values with a stable `DiagCode` from
  `nuni_base::codes`. Never reuse a code number for a different meaning.
- Harness and IO errors use plain `Result<_, String>` or a small error enum per module; the
  binaries print them and exit non-zero.

## Data
- Store data in flat arrays addressed by `u32` newtype IDs (`newtype_index!`), not in pointer
  trees. Variable-length children go in a shared `extra` array as `(start, len)`.
- Spans are byte offsets. Convert to lines and columns only at the output edge, through
  `LineIndex`.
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
- Oracle tests need the Linux x86-64 elm binary. Elsewhere they skip visibly;
  `NUNI_REQUIRE_ORACLE=1` turns a skip into a failure.

## Naming and style
- `rustfmt` with the repository's `rustfmt.toml`; `cargo clippy --workspace --all-targets -- -D warnings` is clean.
- Types `UpperCamelCase`, IDs end in `Id`, constructors are `new`/`from_*`, fallible
  conversions are `try_*` or return `Option`.
