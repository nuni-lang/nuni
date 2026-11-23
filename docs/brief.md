# nuni — brief: the frontend

Tags: **[U]** stated by the user, **[P]** proposed by Claude and accepted with the brief.

## Problem
- [U] nuni will be its own language and toolchain (compiler, formatter, LSP, test runner), eventually compiling to native, reference-counted Linux x86-64 with its own backend: no libc, no LLVM. It borrows Elm's syntax and nothing else. Once parity is reached, Elm stops mattering and the language diverges freely.
- [U] Before it diverges, it needs a frontend we can trust. Elm has no spec and no conformance suite ([P] research, see Prior art). The official Elm 0.19.1 compiler is the cheapest correctness oracle available, and parity with it is how we prove the frontend right. Parity is a means, not a product promise.
- [U] The frontend must be fast, idiomatic, data-oriented Rust, built on canonical, well-chosen algorithms and documented to an academic standard. It is not a line-by-line port of the Haskell compiler.

## Goals
- [U] Parse, canonicalize, infer types and check exhaustiveness for every module in the parity corpus, producing a fully typed IR that can be dumped.
- [U] Parity with the reference on the corpus: 100% identical accept/reject decisions per module, 100% identical inferred types for every top-level definition, and the same error category and source span for rejected modules.
- [U] A lossless CST from day one, as the base for the formatter and LSP: printing a parsed file reproduces it byte for byte, for valid and broken input alike.
- [U] Recover from errors from day one. The parser always yields a full tree, and the checker continues and reports multiple errors.
- [U] A cold full check of the corpus at least 10x faster than the fastest of elm 0.19.1, 0.19.2 and 0.19.3 on the same Linux x86-64 machine. [P] Single-threaded lexing plus parsing at or above 1M lines/sec.
- [P] Never panic on any input. Fuzzing enforces it.
- [U] Thoroughly documented. [P] Every module states its algorithm and cites the paper or source it comes from. Every public item has docs.

## Non-goals
- [U] Backend, code generation and optimization passes such as decision trees and the global dependency graph. They will be designed with the backend.
- [U] Formatter, LSP and test runner. The CST and error recovery must serve them, but they are not built now.
- [U] Any Elm compatibility after parity: the package ecosystem, The Elm Architecture, kernel JavaScript, ports and effect-manager runtime semantics, JS output. [P] Kernel imports, `effect module` headers and infix declarations are supported only as far as type-checking elm/core and other kernel packages requires, and are isolated so they can be removed later.
- [U] A package manager: no version solver, no network, no publishing. Dependencies come from the existing `~/.elm/0.19.1` cache.
- [U] Elm's exact error wording. The wording is ours to improve.
- [U] Reproducing bugs that later releases fixed. [P] They are handled by the deviations ledger (see Constraints).
- [P] GLSL shader blocks: no parity. Modules that use `[glsl|` are excluded from the corpus, since the feature is dropped anyway.
- [P] Windows.

## Scenarios
1. **Inspect a file.** [P] Run `nuni dump {tokens,cst,ast,types} File.elm` and see the stage's output. Reprinting the CST equals the input byte for byte. Every top-level definition shows its inferred type.
2. **Prove parity.** [P] One script fetches the corpus and builds the oracle with elm 0.19.1. One command runs nuni against it and prints a report of mismatches by category. On the finished frontend the report is empty.
3. **Check a real project.** [P] In a directory with an `elm.json` application whose dependencies are in `~/.elm`, `nuni check` type-checks every module. In a file with several independent errors, it reports all of them with correct spans.
4. **Benchmark.** [P] One command runs a cold full check of the corpus with nuni and with each of elm 0.19.1, 0.19.2 and 0.19.3, and prints the ratio against the fastest. It must be at least 10x on Linux x86-64. A separate parse benchmark shows at or above 1M lines/sec on one thread.
5. **Survive garbage.** [P] Truncated, mutated or random input never crashes. The tree still reprints the input exactly, and errors are reported.

## Quality bar
- [U] Correctness comes from parity on the corpus. [P] The corpus is the latest version of every package on package.elm-lang.org that builds with 0.19.1 (about 3,000), plus large apps: rtfeldman/elm-spa-example, dillonkearns/elm-pages, NoRedInk/noredink-ui, elm-in-elm/compiler and dwayne/elm-conduit. It is fetched by script and never committed.
- [P] Published packages are all valid code, so error parity needs a negative suite: elm-format's `tests/test-files/bad`, hand-written cases for each error category, and mutants generated from corpus files, each judged by the oracle.
- [U] Speed is at least 10x the fastest official release (0.19.1, 0.19.2 or 0.19.3, taking the best per run) on a cold corpus check, measured on Linux x86-64. The reference machine is the dev box, a Ryzen 9 5900X (12 cores, AVX2, no AVX-512).
- [U] Platforms: builds and passes tests on Linux and macOS, x86-64 and ARM64. SIMD goes through portable `std::simd`.

## Constraints and outside commitments
- [U] Rust, with nightly allowed. That makes `std::simd` usable; it is still unstable as of 2026 (rust-lang/rust#86656).
- [U] License: MIT OR Apache-2.0.
- [U] Clean room with respect to Spottt/elm-compiler: used only as a second oracle and a benchmark to beat; none of its code is used. [P] The Haskell source of elm/compiler (BSD-3) may be read as the de-facto spec of behavior, but is not translated.
- [U] The reference is elm 0.19.1 plus a **deviations ledger**: bug fixes from 0.19.2 and 0.19.3 that nuni adopts. [P] The harness runs all three official binaries. Each module where they disagree is triaged once:
  - a fix is adopted and recorded in the ledger with its reason and a test pinned to the chosen behavior;
  - a regression or incidental change stays as 0.19.1 has it.
  - [P] The ledger is seeded from the release notes, Spottt's compatibility notes and Zokka's `FIXED_BUGS.md`.
- [U] The official elm binaries are test-harness dependencies only, never runtime ones.
- [P] Corpus sources keep their own licenses and are not redistributed.

## Prior art
- **elm/compiler 0.19.1** (Haskell, BSD-3) is the oracle, at about 130k lines/sec (discourse.elm-lang.org/t/10521). Take: a rank/pool union-find HM solver (`Type/Solve.hs`), Maranget exhaustiveness (`Nitpick/PatternMatches.hs`), the layout rules in `Parse/Space.hs`. Avoid: the slow `.elmi` handling of large record aliases (discourse.elm-lang.org/t/9028).
- **Spottt/elm-compiler** (Rust, BSD-3, alpha, started 2026-09) proves the approach works by comparing its diagnostics against the official binary. It documents how 0.19.1, 0.19.2 and 0.19.3 differ observably, and the official bugs it chose not to reproduce. We will need the same list.
- **elm-ast / elm-fmt** (joshburgess/elm-assist) is a Rust parser and formatter that round-trips 291 real files. It shows losslessness is achievable, and its files serve as a cross-check.
- **rust-analyzer's rowan** (green/red lossless trees), **Carbon** (vectorized, index-based parse trees), **Zig** (data-oriented AST) and **oxc** (arena AST) are design references for the CST and IR.
- **Roc** (rtfeldman.com/rust-to-zig) rewrote its Rust compiler, citing problems spread across several phases and slow cargo builds. Lesson: make phase boundaries and data layouts deliberate from the start, and keep build times in check.
- **Guida** (Elm in Elm) runs out of memory on projects of 150–200K lines. Memory per line is part of the bar, not only speed.

## Riskiest assumptions
1. *The oracle can give types for every top-level definition.* **Tested:** `--docs` is unusable (it requires doc comments and an explicit exposing list), but `.elmi` files of an application whose module says `exposing (..)` do contain the inferred types of unannotated definitions. No public `.elmi` decoder exists. **Spike:** port the `Data.Binary` instances into a decoder, and check that rewriting a header to `exposing (..)` never changes a module's decision.
2. *The corpus can be built by the oracle.* **Tested:** `/all-packages` and each package's `endpoint.json` (a GitHub zipball) both respond. **Spike:** turn each package into a buildable app and measure the yield; missing or kernel-only packages are excluded with a reason.
3. *A lossless, error-recovering CST can reach 1M lines/sec.* **Spike:** a lexer and CST prototype on the corpus, before the parser design is locked.
4. *A data-oriented frontend gives 10x on the full pipeline, not only on parsing.* Elm's time goes into type checking and interfaces as well. **Spike:** profile the fastest official release on the corpus to see where its time goes.
5. *Error categories and spans can be compared mechanically.* **Spike:** map the `--report=json` titles and regions to nuni's categories on the negative suite.
6. *Parity on Unicode identifiers matches GHC's `Data.Char` tables of 0.19.1's build.* **Spike:** run a differential test over all code points.

## First version
[P] A Rust workspace: the frontend library (lexer, lossless CST, canonicalizer, type checker, exhaustiveness checker, typed IR), a dev CLI with `dump`, `check` and `bench`, the parity harness (corpus fetcher, oracle builder, `.elmi` decoder, mismatch report), and fuzzers. It is done when the parity report on the corpus and the negative suite is empty and the speed gate passes. It is built for the user as nuni's foundation, not for Elm users.
