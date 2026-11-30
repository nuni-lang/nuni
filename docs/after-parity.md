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
Agreed with the owner (2026-11-29), as the target; commands arrive with the pieces they need.
One cargo-style binary, one name per command and per flag: no aliases, no short flags.

| Group | Commands |
|---|---|
| Starting a project | `new <name>` (`--lib` for a package), `init` (in the current directory) |
| The everyday loop | `check`, `build` (`--release`), `run`, `test`, `bench`, `format` (`--check`, `-` for stdin), `fix` |
| Dependencies | `add <pkg>[@version]`, `remove <pkg>`, `update [pkg]`, `tree` |
| Publishing | `diff [v1] [v2]` (public API changes), `bump` (next version from the diff), `publish` (refuses when `bump` disagrees) |
| Tools | `doc`, `lsp` (stdio), `mcp` (stdio), `explain <code>`, `clean`, `debug` (hidden: phase dumps, `--through`) |

- `--watch` is a shared flag on `check`, `build`, `test` and `run`, not a command.
- Global flags: `--quiet`, `--verbose`, `--color auto|always|never`,
  `--message-format human|json` (one JSON shape for CI and editors; today's `--json` grows
  into it), `--directory <dir>`.
- Every command finds the manifest upward, like cargo. Exit codes: 0 ok, 1 errors reported,
  2 usage, as `check` has now.
- **Tests follow elm-explorations/test**: test modules live in `tests/`; every exposed value
  of type `Test` (`describe`, `test`, `fuzz`, `Expect`) is found and run, with no `main`.
  `nuni test [files]`, `--seed <n>`, `--fuzz <runs>`.
- **Benchmarks the same way**: exposed `Benchmark` values in `benchmarks/`, an API shaped
  like elm-explorations/benchmark (`describe`, `benchmark`, `compare`); `--save <name>` and
  `--baseline <name>` compare against earlier runs.
- **`doc`**: the compiler emits structured docs (module and value comments, checked types),
  and `nuni doc` renders them into a static site in the build directory: the project and its
  dependencies, cross-linked, with search; `--open`, `--json` for the data alone. One
  renderer, shared with any future registry. Examples in doc comments are compiled and run
  by `nuni test`. **The site is beautiful**: a designed, modern reading experience
  (typography, layout, dark mode, fast search), not the generic generated look. Treat its
  design as product work, not an afterthought.
- No `repl`: there is no interpreter. No `lint` (warnings belong to `check`), no `watch`
  command, no `install`, no toolchain manager for now.
- `fix` applies the compiler's suggested fixes. Open: whether it also migrates code across
  language changes, Elm to nuni included (recommended).
- Open: packages from git and paths first, a registry later (recommended); `run <file>`
  without a project, for scripts (recommended).
- Parser: `clap` with derive, in the `nuni` binary only (D10 stays for the frontend crates).
  The switch happens in E7, where the CLI is reworked (owner, 2026-11-29); the developer
  dumps move under `debug` when `format` arrives.

### Diagnostics for humans and for machines (owner, 2026-11-29)
nuni is a personal project, so no model will have been trained on it: everything an LLM needs
must come from the tool itself, current and versioned with the compiler.
- **Data first.** `Diagnostic` stays plain data with a stable code (never re-meant), a primary
  span, labels, and from the first divergence from Elm's wording a help text and suggested
  fixes as text edits. The frontend crates never render.
- **Rendering at the edge.** The `nuni` binary renders the human form with a snippet renderer
  (miette, ariadne or annotate-snippets: chosen when nuni's messages start to differ from
  Elm's); `--message-format json` gives the same data, byte offsets and line/column both.
- **`explain <code>`** pages are written for people and models alike: the rule, a minimal
  wrong and right example, the fix. They are part of the docs `doc` and `mcp` serve.
- **`nuni mcp`**: a Model Context Protocol server over stdio (Svelte ships one for the same
  reason). Tools: the language guide and spec, bundled in the binary, with search; package API
  docs (the `doc` data); `check` of a file or project returning the JSON diagnostics;
  `explain`; type and documentation at a position; `format`; `fix` returning edits. It is a
  thin layer over the LSP's engine (the per-module `Session` of E2), so it comes after `lsp`.
  Its protocol crate, like `clap`, lives in the binary only.
- **Order:** the JSON format and `explain` first (they serve CI, editors and models), then
  `lsp`, then `mcp`.

## Performance after the elegance phase
Milestone 6 closed below its 10x bar on two gate projects (owner's decision, 2026-11-29):
noredink-ui 8.7x, elm-pages 8.2x, mega 18.1x (`docs/perf-log.md`, "CP5"). Measured levers,
for the performance passes that follow the elegance phase:
- **Overlap analysis with parsing.** A schedule simulation from logged parse and analysis
  times ends analysis 7.5–8.6 ms sooner on noredink-ui and 5.1–7.4 ms on elm-pages when each
  module's analysis starts as soon as it and its imports are done, instead of after the
  phase-2 barrier. It needs an append-only interner that phase 3 reads while phase 1 adds to
  it, and cycle detection per finished subgraph (D8 and the concurrency model change).
- **Chain-bound modules.** elm-pages' longest import chain is 21.2 ms on one thread, 8.1 ms of
  it one module (`Test.PagesProgram`); in parallel, busy time is about 1.4x the one-thread sum.
- **Process exit** is about 4 ms of the 34 (a bare start is 0.64 ms).
- Rejected with measurements: mimalloc (+2–9%), parsing every file up front (no gain).
