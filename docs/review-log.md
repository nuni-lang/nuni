# Review log

Findings from checkpoint reviews that were not fixed immediately, grouped by milestone and checkpoint.

## M1 — checkpoint 1 (workspace, nuni_base)
- **I12 coverage across files and well-known names (reviewer N2).** The seeded interner shuffles only within one merge; well-known names keep IDs 0..17 and earlier files' names stay below later files'. A Symbol-order leak between a user name and a well-known name, or across files, is invisible to the I12 diff. Fine for single-module M1. Before M3's cross-module I12: also permute merge order across files and offset well-known IDs in the seeded mode, or document why not.
- **Phase-2 interner overflow (reviewer N4).** `Interner::intern` `expect`s on u32 overflow of the session buffer (more than 4 GiB of distinct names). Phase 2 runs outside per-module `catch_unwind`, so this would abort the check rather than give `Limit`. Give phase 2 a fallible path when the driver gets its phase 2 (M3).

## M1 — checkpoint 6 (end to end)
- **Ledgered conformance tests (reviewer N3).** With `-- ledger:`, `run` skips only the header-vs-oracle check, and `compare` still checks nuni against the oracle. A ledgered test (nuni follows the header, the oracle disagrees) would fail, and nuni is never checked against the header directly. Before the first ledger entry (M2+): check nuni against the header, and the header against the oracle unless a ledger entry is cited.
- **Conformance project IDs (reviewer N5).** Conformance projects are materialized under `$NUNI_CACHE/conformance/`, so their project ID uses that absolute path, not the test's path in the repo. No conformance records are persisted yet; fix before they are.

## Acceptance (milestone 1), deferred
- Parity record directories are keyed by the project path as typed (`.`, `p1` and `$PWD` give three) and never cleaned. Key them by the canonical path, and prune old ones.
- An oracle failure's reason is Elm's raw JSON report, cut to 160 characters; render its message text instead.
- `decode` errors on empty or truncated input read as decoder internals (`values: bad count 65536`); say "truncated" when the reader runs out of input.
- A SIGKILL during `run` leaves `~/.cache/nuni/work/.<hash>.stage-*` directories; harmless, but sweep stale ones at startup.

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


## Lessons — milestone 2
- Decide every adjacency and position rule site by site from Elm's source (`word1` byte adjacency, `getPosition` comparisons, `chompAndCheckIndent`), and mirror Elm's commit points: where Elm commits after a token (a negated argument, `(`), report an error instead of falling back. Reviewers caught three fall-backs that accepted what Elm rejects.
- Take reserved-word and reserved-operator lists from Elm's tables, not from intuition: `..` is an operator to `Symbol.operator`, and the same mistake shipped twice (expressions, then exposing lists).
- Enforce a structural invariant on the structure produced, not on the recursion that produces it: wrapper nodes and the iterative `r.a.b` wrap escaped a recursion counter, so the CST could be 5x (or unboundedly) deeper than I5 said.
- No per-call search over a whole file's side table: `advance_elm_col` binary-searched every `\r` range per token (W1 −8% once fixed) and `LineIndex` scanned each long line per diagnostic (quadratic). Keep a cursor.
- When two implementations share code, their differential test cannot see a bug in it: add an independent oracle (lexer columns against `LineIndex`). Locality tests must compare structure too: diagnostics alone missed a recovery that swallowed a clean declaration.
- Cap every run (`systemd-run MemoryMax`, `timeout`, `nice`) and guard every repeated-item loop against no progress: one uncapped test spun on a non-consuming parser and crashed the desktop.
- Harness code duplicates fast: cleanup merged six staging copies, three exit-code rules and four corpus constructors. Write the second use as a shared helper.
- The oracle has quirks worth a test each: a local module named like a dependency's is never parsed, one error title ends in `?`, and a fixed elm-format checkout's 0.17/0.18 files exercise old syntax. Log implementation accidents in `docs/elm-legacy-decisions.md`.

## M2 checkpoint 4 (module structure)
- N2 (for M3/M4): `tests/conformance/grammar/kernel-effect-module` matches the oracle at Names only because nuni reports UNSUPPORTED for the custom type, while Elm rejects for missing effect-manager functions. When sema handles custom types, nuni needs Elm's effect-manager checks for this test to keep passing.

## M2 CP6: views, driver, projection
- N2: nothing checks that every `SyntaxKind` has an `ast` view; add a kind-to-view test when the next kind is added (CP7 recovery may add none).
- N4: a module with a late `Internal` counts as matched and as a mismatch in the `corpus check` and `negative check` summaries (the exit code is right, and unit-tested since the M2 cleanup's `run::Tally`); give internal errors their own count in `Tally`.

## M2 CP7: recovery and robustness
- N4: I9 drops every diagnostic at the first token after the mutated declaration, in both trees; the item-tree comparison covers swallowed or split items. Count how often the exclusion fires and print it with the kept/erroneous line.

## M2 CP8: negative suite and speed
- For M3: Elm 0.19.1 never parses a local module named like a dependency's module. `crawlModule` (Build.hs:257-260) makes it `SBadImport Ambiguous`, which `checkModule` turns into `RNotFound`: as a root (`elm make src/Dict.elm` with garbage inside) it exits 0 with no error; a module that imports it gets `AMBIGUOUS IMPORT` (checked by the CP8 reviewer with the oracle). The driver must mirror both once it loads dependencies; then drop the negative suite's exclusion and add conformance tests for both.
- N1: mutant directories are only written into; if `corpus.toml` changes, an id can map to another package and stale `.elm` files stay. Rebuild a mutant directory as a staged copy renamed into place when its file set changes (before the suite is widened in M3).
- N2: mutants of kernel packages (12, e.g. `comment-7-146` from elm/core) lack the kernel `.js` files, harmless through Syntax but a broken package past it (`crawlModule` gives `NotFound`). Copy the member's kernel `.js` files before M3 compares past Syntax.

## Acceptance (milestone 2), deferred
- `dump tokens` and `dump cst` still run the whole check (they now print only syntax diagnostics): on `x = f a a …` with 1M arguments that is 2.4 s and 420 MB, against 0.01–0.2 s for syntax alone. Give `dump` a parse-only path when the driver's phase 2 is reworked (M3).
- The deviations ledger (`parity/ledger.toml`) does not exist yet; the spec now says it is created with its first entry. The first candidate is I5's depth limit, which refuses programs elm accepts (600 nested parentheses).


## M3 CP2: dependencies and IR
- N3 (for M4): `nuni_side::to_raw` gives `nuni:Internal.BadExtension` for a record whose extension resolves to another record; the oracle side (`elmbin::to_raw_in`) merges the fields. When M4 freezes row-unified records, flatten the same way, or Gate B reports false mismatches.

## M3 CP3: driver
- N2 (part): the harness's "dependency … but Elm built it" mismatch (`run.rs` `compare_project`) has no test; add one with a fixture whose dependency nuni rejects.
- N5: cycle members carry no diagnostic, so `nuni check` prints `A: import cycle` without the cycle. Add an Imports-phase diagnostic (or `ProjectResult` project errors) listing Elm's `BP_Cycle` members.
- N1: an interner overflow in phase 2 panics instead of a `Limit` (unreachable in practice).

## M3 CP4+5: environment, exports, declarations and types
- N2: `TypeBuilder` turns a type past depth 1,000 into `Error` with no `Limit` (the architecture's type-term limit is 10,000, with `Limit`); a port behind a deeper alias chain would get a false BAD_PORT. Give it the I5 limit and a diagnostic; the alias-expansion memo (`TypeBuilder::expanded`) is keyed without depth, so a cut-off `Error` must not be reused at a shallower depth (cache the limit with it).
- N5: `ty()` allocates its children and arguments per type node and `own_tokens` per call; the plan says canonicalization allocates nothing per name. Move them to the scratch pool before CP8's speed gate.

## M3 CP6: expressions, patterns and Check R
- N2: `run::unjudged` reaches its fixed point with one pass per newly unjudged module: O(n²) on a long blocked chain sorted against its import order. Walk nuni's resolved import graph in topological order instead.

## M3 CP7: corpus, negative suite, ledger and spec
- N1: `judge_ledgered` counts an oracle "not compared" line as the disagreement that justifies an entry (nesting-limit needs that: nuni's `Limit` is not comparable), so an oracle timeout would hide a stale entry. When an entry is not about limits, require a mismatch line for it.
