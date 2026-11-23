# Review log

Findings from checkpoint reviews that were not fixed immediately, grouped by milestone and checkpoint.

## M1 — checkpoint 1 (workspace, nuni_base)
- **I12 coverage across files and well-known names (reviewer N2).** The seeded interner shuffles only within one merge; well-known names keep IDs 0..17 and earlier files' names stay below later files'. A Symbol-order leak between a user name and a well-known name, or across files, is invisible to the I12 diff. Fine for single-module M1. Before M3's cross-module I12: also permute merge order across files and offset well-known IDs in the seeded mode, or document why not.
- **Phase-2 interner overflow (reviewer N4).** `Interner::intern` `expect`s on u32 overflow of the session buffer (more than 4 GiB of distinct names). Phase 2 runs outside per-module `catch_unwind`, so this would abort the check rather than give `Limit`. Give phase 2 a fallible path when the driver gets its phase 2 (M3).

## M1 — checkpoint 4 (oracle runner)
- **Project input for the corpus (reviewer N3).** `read_project` hashes and copies every `.elm`/`.json` under the project directory (including `node_modules/`, `.git/`, `tests/`) and misses `source-directories` outside it (`"../shared"`). Fine for M1 fixtures; in M2 derive the oracle input from `elm.json` and its source directories.

## M1 — checkpoint 6 (end to end)
- **Ledgered conformance tests (reviewer N3).** With `-- ledger:`, `run` skips only the header-vs-oracle check, and `compare` still checks nuni against the oracle. A ledgered test (nuni follows the header, the oracle disagrees) would fail, and nuni is never checked against the header directly. Before the first ledger entry (M2+): check nuni against the header, and the header against the oracle unless a ledger entry is cited.
- **Conformance project IDs (reviewer N5).** Conformance projects are materialized under `$NUNI_CACHE/conformance/`, so their project ID uses that absolute path, not the test's path in the repo. No conformance records are persisted yet; fix before they are.

## Acceptance (milestone 1), deferred
- Parity record directories are keyed by the project path as typed (`.`, `p1` and `$PWD` give three) and never cleaned. Key them by the canonical path, and prune old ones.
- An oracle failure's reason is Elm's raw JSON report, cut to 160 characters; render its message text instead.
- `decode` errors on empty or truncated input read as decoder internals (`values: bad count 65536`); say "truncated" when the reader runs out of input.
- A SIGKILL during `run` leaves `~/.cache/nuni/work/.<hash>.stage-*` directories; harmless, but sweep stale ones at startup.
- The spec has no module chapter yet: the header rule (MODULE NAME MISSING, path-name match) and "at least one declaration" need rules and conformance tests when the module grammar is specified.

## Lessons — milestone 1
- Walk every type built by unification with visit marks or a memo: they are DAGs, and a tree walk was exponential (1 KB module hung). Cap tree-expanding printers.
- Count every inference step against the work budget, instantiation copies included; otherwise chained definitions cost O(N²) time and memory.
- Never recompute per-token data from the start of a line or file (columns, spans): compute incrementally or from neighbours. Twice this was O(n²) or O(n log n).
- Use `FxHashMap` from `nuni_base` and flat arrays over dense IDs; std's SipHash was 25–35% of all instructions. Never clone a whole table into an interface.
- Read the Elm source for every rule nuni copies (tabs in comments, `\r` columns, class meets, verdict precedence, headers); reviewers caught guesses each time. Elm's `--report=json` has raw control characters: escape before parsing.
- Build a test's expected values independently: a comparator test built on `normalize` hid a broken `normalize`.
- Scripted edits must assert each match; `rustfmt` rewraps lines and silent misses shipped twice. Never use a fuzzy regex fallback (one deleted a function body).
- After a mutation check, `touch` the restored file: an older mtime lets cargo reuse the mutated build.
- Test the empty and degenerate shapes of every input (empty file, no header, header only, comments only) against the oracle; every fixture had a header and a declaration, so three Elm rejections went unnoticed until acceptance.
- Test each command's printed output and exit codes, not only the library underneath: decode's printer and run's exit code were wrong over correct, tested libraries.

## M2 checkpoint 2 (scalar lexer)
- N4 (done in CP4: `grammar/annotation-doc-between.elm`, rejected by both): a doc comment between an annotation and its definition.

## M2 checkpoint 4 (module structure)
- N2 (for M3/M4): `tests/conformance/grammar/kernel-effect-module` matches the oracle at Names only because nuni reports UNSUPPORTED for the custom type, while Elm rejects for missing effect-manager functions. When sema handles custom types, nuni needs Elm's effect-manager checks for this test to keep passing.

## M2 CP5: expressions and layout

## M2 CP6: views, driver, projection
- N2: nothing checks that every `SyntaxKind` has an `ast` view; add a kind-to-view test when the next kind is added (CP7 recovery may add none).
- N4: a module with a late `Internal` counts as matched and as a mismatch in the `corpus check` summary; give internal errors their own count before CP8 pins `negative check`.

## M2 CP7: recovery and robustness
- N4: I9 drops every diagnostic at the first token after the mutated declaration, in both trees; the item-tree comparison covers swallowed or split items. Count how often the exclusion fires and print it with the kept/erroneous line.
- N1 (round 2): `limit_depth` walks every node on every parse (+6–7% on S5 nest/chain 8x). If `bench parse` needs it back, skip the pass when the parser's deepest counter value proves the tree cannot pass 512 (needs the per-level wrapper constant, about 5, and a test).

## M2 CP8: negative suite and speed
- For M3: Elm 0.19.1 never parses a local module named like a dependency's module. `crawlModule` (Build.hs:257-260) makes it `SBadImport Ambiguous`, which `checkModule` turns into `RNotFound`: as a root (`elm make src/Dict.elm` with garbage inside) it exits 0 with no error; a module that imports it gets `AMBIGUOUS IMPORT` (checked by the CP8 reviewer with the oracle). The driver must mirror both once it loads dependencies; then drop the negative suite's exclusion and add conformance tests for both.
- N1: mutant directories are only written into; if `corpus.toml` changes, an id can map to another package and stale `.elm` files stay. Rebuild a mutant directory as a staged copy renamed into place when its file set changes (before the suite is widened in M3).
- N2: mutants of kernel packages (12, e.g. `comment-7-146` from elm/core) lack the kernel `.js` files, harmless through Syntax but a broken package past it (`crawlModule` gives `NotFound`). Copy the member's kernel `.js` files before M3 compares past Syntax.
- N4 (with CP6 N4): move `negative check`'s summary and exit code into a pure function, unit-test it on synthetic cases (sanity at 14.9%, a not-comparable case, an internal error counted on its own), so the exit-2 branches can fail a test.
