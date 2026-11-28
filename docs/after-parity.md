# After parity: the elegance phase

The owner's direction (2026-11-28). Behavior parity is not the end: the codebase should read
like a work of art, in the tradition of the `/elegant-code` skill (Thompson, Pike, Wirth,
Knuth, Hipp), and academic in the sense that each phase states its algorithm and its sources
before its code.

## Order
1. Parity first. Until then the milestone process stays as it is, guard passes included.
2. Then the elegance phase. Any structural change is allowed: the code is ours. Speed may
   drop during it; it is not held to earlier benchmarks.
3. Performance passes only after that, on the finished foundation, as many as wanted.

Until parity, new code is written with the phase in mind (performance tricks contained in
named places, algorithms that read like their definitions), and no polish is spent on
parity-only code (`nuni_parity`, the corpus), which is deleted.

## Structural backlog
Found reviewing the crate structure (2026-11-28). The `nuni_sema` split itself is in M5
(architecture: M5).
- `infer.rs` (about 3,000 lines in one file) becomes modules that mirror the textbook
  structure: constraint generation by syntactic category, unification, rows, generalization
  and levels, with the guard pass's scratch state (mark/epoch arrays, raw `u32` variables)
  kept in one vocabulary type instead of spread through the algorithm.
- `rng` leaves `nuni_base`: no compiler phase uses it (generators, mutants and the SIMD lexer
  tests do). It moves to `nuni_suite` or behind a test-only feature.
- Diagnostics become data: messages are rendered in one place, not built with `format!`
  inside the passes (39 such calls in `nuni_sema` today, many copying Elm's wording).
- `nuni_elm_project` is replaced by nuni's own project format, and the `nuni` CLI's
  dependency on it goes.
- Each phase module opens with its algorithm and citations (for example Rémy-style rows,
  level-based generalization), and `nuni_recheck` is presented as what it is: a small trusted
  checker behind an untrusted inferencer (the de Bruijn criterion).
- The phase needs a checkable "done": a reviewer reading each phase cold can rebuild its
  algorithm from the first screen and the core types, and every kept performance trick sits
  in a named type or kernel beside its benchmark.

## References (surveyed 2026-11-28)
- Roc's Rust compiler, branch `alpha4-rolling` (`crates/compiler/`; Roc has since moved to
  Zig): `can`, `constrain`, `solve`, `unify` and `types` are separate crates, with problems as
  data and rendering in its own `reporting` crate. The closest model for the `nuni_sema`
  split and for breaking up inference into constraint generation, solving and unification;
  its `design/` docs and the Zig `src/README.md` are worth reading for this phase.
- Elm's own compiler keeps the same three steps as modules (`Type.Constrain`, `Type.Solve`,
  `Type.Unify`).
- Gleam (`compiler-core`): one crate, phases as modules, errors as data with one
  `diagnostic` renderer.
- Alm (github.com/boxed/alm, 2026): the only other Elm compiler in Rust found; one crate,
  phase modules, compared against `elm make` on error fixtures. None of these has an
  independent typed-IR checker like `nuni_recheck`.
