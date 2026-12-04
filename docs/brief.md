# nuni — brief: the frontend

Tags: **[U]** stated by the user, **[P]** proposed by Claude and accepted with the brief.

## Problem
- [U] nuni will be its own language and toolchain (compiler, formatter, LSP, test runner), eventually compiling to native, reference-counted code. [U] (2026-12-04, replacing "Linux x86-64, no libc, no LLVM") The code generator is Cranelift: the toolchain is Rust, so Cranelift becomes part of it. Linux x86-64 is the starting path, not a constraint; nuni aims to be multiplatform, adding architectures and OSes later. libc is allowed, so established libraries (TLS, cryptography, compression and the like) are used rather than reimplemented. [U] (2026-12-04) nuni's own middle end does the optimizing: it hands Cranelift the most efficient IR it can produce (layouts decided, functions specialized, reference counting inserted and minimized), so performance is controlled by nuni and not left to the code generator. It borrows Elm's syntax and nothing else. Once parity is reached, Elm stops mattering and the language diverges freely.
- [U] Before it diverges, it needs a frontend we can trust. Elm has no spec and no conformance suite ([P] research, see Prior art). The official compiler is the cheapest correctness oracle available, and parity with it is how we prove the frontend right. Parity is a means, not a product promise.
- [U] The frontend must be fast, idiomatic, data-oriented Rust, built on canonical, well-chosen algorithms and documented to an academic standard. It is not a line-by-line port of the Haskell compiler.

## Goals
- [U] Parse, canonicalize, infer types and check exhaustiveness for every corpus module, producing a typed IR that can be dumped. [P] The IR holds: the type of every expression and binder; the instantiation at every use of a generalized definition; resolved record fields.
- [P] Parity gates against the reference (see Constraints), each at 100%: (a) the same accept/reject decision per module, and the same rejecting phase (syntax, names, types, patterns); (b) the same type for every top-level definition, compared up to variable renaming after alias expansion, keeping the variable class (`number`, `comparable`, `appendable`, `compappend`).
- [P] Tracked parity metrics, not gates, with deviations ledgered: nuni's first error in the rejecting phase sits at Elm's position; type-error regions match; types match with aliases preserved.
- [P] Modules that Elm blocks because an import was rejected are not compared.
- [P] An independent re-checker validates the typed IR over the whole corpus, since Elm offers no oracle below top level.
- [U] A lossless CST from day one, as the base for the formatter and LSP. [P] Input is bytes and spans are byte offsets, converted to code-point columns for parity and UTF-16 for the LSP. Printing a parsed file reproduces it byte for byte, for valid, broken and invalid-UTF-8 input alike.
- [U] Recover from errors from day one. The parser always yields a full tree. [U] Type checking runs on the declarations that parsed, even in a file with syntax errors. [P] Criterion: breaking one declaration leaves the diagnostics of the others unchanged.
- [U] A cold full check at least 10x faster than the fastest official release (see Quality bar). [P] Single-threaded lexing plus CST construction at or above 1M lines/sec, from in-memory input, averaged over the corpus and also reported in MB/s.
- [P] Lower peak memory than the fastest official release on every gate project.
- [P] No panic, stack overflow or hang on any input. Nesting depth and work have explicit limits, and fuzzing enforces it.
- [P] Checking a module is a pure function of its source and its dependencies' interfaces, so incremental checking stays possible later.
- [U] Thoroughly documented. [P] Every module states its algorithm and cites its source. Every public item has docs.
- [U] An official, **normative** nuni language spec, written and corrected alongside the implementation. When the spec and the code disagree, either the code has a bug or the spec gets an explicit amendment.
  - [U] Format: readable prose, plus a complete formal grammar that includes the layout rules, plus the type system written as inference rules.
  - [U] Coverage: lexing, layout, grammar, modules and names, types and exhaustiveness, stated rigorously; evaluation (strict evaluation, structural equality) described informally until a backend exists.
  - [P] It lives in `docs/spec/`. Every rule has a stable ID and is covered by conformance tests, and a rule is done only when nuni and the oracle agree on its tests.
  - [P] It specifies the language users write. Parity scaffolding (kernel, effect modules, ports, infix declarations) and GLSL are left out. At parity it amounts to the first written Elm specification, and after that every language change starts in the spec.

## Non-goals
- [U] Backend, code generation and optimization passes. They will be designed with the backend.
- [U] Formatter, LSP and test runner. The CST and recovery must serve them, but they are not built now. [P] Incremental checking is not built now either.
- [U] Any Elm compatibility after parity. [P] The following parity scaffolding is isolated and marked for removal: kernel imports; `effect module` headers, ports and infix declarations, supported only as far as type-checking elm/core and other kernel packages requires; Elm-only checks on `main` and port payloads, which are removable rules or excluded by the ledger; the `elm.json` and `~/.elm` loader, which lives in the CLI and harness, never in the frontend library.
- [U] A package manager. Dependencies come from the `~/.elm/0.19.1` cache. [U] There is no on-disk interface cache: dependencies are checked from source on every run, and that time counts.
- [U] Elm's exact error wording. [U] Reproducing bugs that later releases fixed.
- [P] GLSL: modules using `[glsl|` are excluded from the corpus. Also out: Windows, and elm 0.19.4, whose beta (2026-11-02) rewrites the solver and moves errors between phases.

## Scenarios
1. **Inspect a file.** [P] Run `nuni dump {tokens,cst,ast,types} File.elm` to see a stage's output. The CST reprints the input exactly, and every definition and expression shows its type.
2. **Prove parity.** [P] One script fetches the pinned corpus and builds the oracle results, cached by binary hash and corpus snapshot. One command runs nuni and prints mismatches by gate and metric. On the finished frontend the gates are clean.
3. **Check a real project.** [P] In an `elm.json` application with its dependencies in `~/.elm`, `nuni check` checks every module in parallel. A file with several independent errors, including a syntax error, reports all of them.
4. **Benchmark.** [P] One command checks the gate projects with nuni and with each official release, and prints the wall-clock ratio against the fastest, peak memory, and single-thread numbers. A separate benchmark measures parse throughput.
5. **Survive garbage.** [P] Truncated, mutated, deeply nested or random input never crashes or hangs. The tree still reprints the input exactly.
6. **Look up a rule.** [P] A migrating Elm user opens `docs/spec/`, finds the layout or type rule that governs their code, reads its prose and formal form, and follows its ID to the conformance tests that exercise it.

## Quality bar
- [U] The corpus is the latest version of every 0.19.1-buildable package, plus large apps (elm-spa-example, elm-pages, noredink-ui, elm-in-elm/compiler, elm-conduit). [P] It is pinned by registry snapshot and commit SHA, fetched by script, never committed, and its dependencies are resolved by a solver inside the harness.
- [P] Types come from `.elmi` files of a second build in which module headers are rewritten to `exposing (..)`; verdicts and errors come from the untouched source only. If the rewritten build fails, modules are rewritten one at a time. Kernel packages are compared against the exposed interfaces in `artifacts.dat`.
- [P] Inference is exercised through an annotation-stripped variant of the corpus, judged by the oracle. Annotated definitions alone test almost nothing.
- [P] The negative suite is fixed by seed and size and stratified by phase. It contains: elm-format's test files, both `bad` and valid; hand-written cases for each phase; corpus mutants; layout perturbations (re-indented code, split or joined lines, comments inserted between tokens), because the corpus is nearly all elm-format output.
- [U] Speed is checked in parallel, at default threads on both sides, against the fastest of 0.19.1, 0.19.2 and 0.19.3. [P] Measurement: wall clock, warm page cache, `elm-stuff` deleted, package artifacts present; on pinned large projects, at least one of 150K lines or more (assembled from corpus code if no open project is that large); single-thread numbers (`+RTS -N1` against `-j1`) also reported. Reference machine: Ryzen 9 5900X (12 cores, AVX2).
- [U] Builds and passes tests on Linux and macOS, x86-64 and ARM64. [P] Off Linux x86-64, the tests are unit tests, fuzzing and the cached oracle results.

## Constraints and outside commitments
- [U] Rust, with nightly allowed. [P] The nightly is pinned. `std::simd` is used where a profile shows it pays. [U] The Polonius borrow checker is used. **Tested:** on nightly 2026-11-03 `-Zpolonius` defaults to `next`, and NLL problem case #3 compiles without a flag while stable 1.99 rejects it, so code that relies on Polonius ties nuni to nightly.
- [U] License: MIT OR Apache-2.0.
- [U] Clean room with respect to Spottt/elm-compiler: it is informational only, never a gate, and none of its code is used. [P] elm/compiler's Haskell source (BSD-3) may be read as the spec, but is not translated.
- [U] The reference is elm 0.19.1, plus a deviations ledger that adopts fixes from 0.19.2 and 0.19.3. [P] The three binaries are frozen by hash, and the harness runs all three. Ledger entries are rules or normalizations, not per-module verdicts, each with a reason and a pinned test. Two of them: 0.19.2's 0-based JSON regions are normalized; a separate class covers bugs present in all releases that nuni declines to copy, each with a reproduction.
- [P] A module on which the oracle crashes or times out is excluded and counted. The ledger is seeded from the release notes, Spottt's compatibility notes and Zokka's `FIXED_BUGS.md`.
- [U] The official binaries are harness dependencies only, never runtime ones. [P] Corpus sources keep their own licenses and are not redistributed.

## Prior art
- **elm/compiler 0.19.1** (Haskell, BSD-3) is the oracle, at about 130k lines/sec (discourse.elm-lang.org/t/10521). Take: the rank/pool union-find solver (`Type/Solve.hs`), Maranget exhaustiveness (`Nitpick/PatternMatches.hs`), the layout rules (`Parse/Space.hs`). Avoid: the expansion of large record aliases inside `.elmi` files (discourse.elm-lang.org/t/9028).
- **Spottt/elm-compiler** (Rust, BSD-3, alpha, 2026-09) does differential diagnostics against the official binary. It lists how the releases differ and the official bugs it chose not to reproduce.
- **elm-ast / elm-fmt** (joshburgess/elm-assist) is a Rust parser and formatter that round-trips 291 real files.
- **rowan** (rust-analyzer), **Carbon**, **Zig** and **oxc** are design references for the lossless trees, index-based data-oriented trees and arenas.
- **Roc** (rtfeldman.com/rust-to-zig) rewrote its Rust compiler over problems spread across phases and slow builds: make phase boundaries and layouts deliberate. **Guida** runs out of memory at 150–200K lines: memory is part of the bar.

## Riskiest assumptions
1. *The oracle can give types for every top-level definition.* **Tested:** `--docs` is unusable, but `.elmi` files built with `exposing (..)` hold the inferred types of unannotated definitions. **Spike:** write an `.elmi` and `artifacts.dat` decoder by porting the `Data.Binary` instances, and measure how often the rewritten build fails.
2. *The corpus can be built by the oracle.* **Tested:** the registry and source endpoints respond. **Spike:** measure the share of packages that build as applications, and what fraction of definitions are unannotated.
3. *A lossless, recovering CST reaches 1M lines/sec.* **Spike:** a lexer and CST prototype on the corpus.
4. *Data-oriented design gives 10x on the full pipeline, including dependencies checked from source.* **Spike:** profile the fastest release on the gate projects.
5. *The rejecting phase and error positions can be compared mechanically.* **Spike:** map `--report=json` titles to phases on the negative suite.
6. *Unicode identifiers match the GHC `Data.Char` tables in 0.19.1's build.* **Spike:** a differential test over all code points.

## First version
[P] A Rust workspace containing the frontend library (lexer, lossless CST, canonicalizer, type checker, exhaustiveness checker, typed IR, re-checker); a dev CLI with `dump`, `check` and `bench`; the parity harness (corpus fetcher and solver, oracle runner and cache, `.elmi` decoder, mismatch report); fuzzers; and the language spec with its conformance tests. It is done when the parity gates are clean on the corpus and the negative suite, the speed and memory gates pass, and every rule in the spec has passing conformance tests. It is built for the user as nuni's foundation.
