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
- Inference's scratch state (mark/epoch arrays, raw `u32` variables) becomes one vocabulary
  type. (M5 CP1 already split `infer.rs` into a module tree by job, with the store's layout
  code in its own module.)
- `rng` leaves `nuni_base`: no compiler phase uses it (generators, mutants and the SIMD lexer
  tests do). It moves to `nuni_suite` or behind a test-only feature.
- Diagnostics become data: messages are rendered in one place, not built with `format!`
  inside the passes (39 such calls in `nuni_sema` at M4, many copying Elm's wording).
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

## The `nuni` toolchain CLI
The owner's direction (2026-11-29): one cargo-style binary, well organised, eventually. The
command set is a sketch, not fixed:

| Command | Does | Comes with |
|---|---|---|
| `nuni check` | type-check the project, no output files | exists (developer form) |
| `nuni build` | compile | the backend |
| `nuni run [--watch]` | build and run; `--watch` rebuilds on change | the backend |
| `nuni format` | format files in place (`--check` for CI) | formatter parity |
| `nuni test [--watch]` | run the project's tests | a test runner (needs the backend) |
| `nuni bench` | run the project's benchmarks: medians, spread, and A/B against a saved baseline | the backend, after `test` |
| `nuni lsp` | the language server on stdio | divergence (Editor tooling, language-ideas.md) |
| `nuni add <pkg>`, `nuni rm <pkg>` | edit the project manifest's dependencies | nuni's own project format and packages |

Decisions, OPEN:
- **Parser: `clap` with derive**, in the `nuni` binary only. D10 (std-only) stays for the
  frontend crates; the architecture's "the CLI uses `std` only" line is relaxed when the
  switch happens. Reason: subcommands, help, completions and errors come consistent and free,
  and the binary is the one place a dependency costs nothing in the hot path.
- **When:** at the first second real command (`format`, after formatter parity), not before:
  today's CLI is a developer tool for parity, and reshaping it twice buys nothing.
- **The developer dumps** (`--through`, token/CST/HIR/type dumps, `--json`) move under one
  hidden group, `nuni debug <phase> <file>`, so the user-facing surface stays the short list
  above.
- **Shape rules:** every command works from any directory inside a project (it finds the
  manifest upward, like cargo); `--watch` is a shared flag (`check --watch`, `test --watch` too) rather than
  a `run`-only one; `rm` is an alias of `remove`; exit codes are 0 ok, 1 errors reported,
  2 usage, as `check` already does.
- Likely additions when their pieces exist: `new`/`init`, `doc` (already in the "one binary
  for everything" list in language-ideas.md).
