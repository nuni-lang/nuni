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

## Lessons — milestone 3
- Give the gate a workload of every shape the milestone adds: all workloads had one user module, so an import scope costing importers × interface size (quadratic; 19% of noredink-ui) passed eight checkpoints and the guard gate. Write multi-module and big-interface workloads into the plan when imports or interfaces arrive.
- Never copy a published interface into each importer: keep the import, resolve a name at its use by binary search in the sorted `by_name`, and replay imports in order for Elm's `Map.union`/`Map.insert` rule. Per-module cost must be O(imports + explicit entries).
- Measure every cache with it removed before keeping it: the operator memo hid a slow path that cloned a list per use; resolving at import made the memo unnecessary.
- A locality or determinism test needs something that could change: corpus modules have no Names errors (plant one and compare resolution digests, not only diagnostics), and two interner seeds missed a planted order bug that four caught.
- Read Elm's project rules per package scope and per entry point (`Build.hs`, `Outline.hs`), and test them through the CLI: kernel imports, shadowed modules and elm.json's required dependencies differ between root and dependency, and acceptance found the last two.
- Never hold oracle outcomes in memory across a suite: compare each case in its callback (an OOM at 2,300 mutants) and bound the worker queue (cached outcomes outran the comparisons). Elm alone can take 3 GiB on one mutant: run fresh mutant builds with `--jobs 1` under the 6 GiB cap.
- A harness rule of my own invention produced 299 false mismatches; derive every comparison rule from the oracle's source or output, and tell the reviewer when one is withdrawn.
- When the implementation adds a field to a planned type, recheck the plan's other shapes that carried the same fact (the interface gained its name; the driver's table kept a second copy).
- Messages must name the thing that is wrong (the exposed item, the two operators, the type variables): reviewers and the tester could not tell which of several entries was meant.

## Lessons — milestone 4
- Judge scaling on instruction counts, not wall time: fixed costs hid two superlinear terms (importers × interface ground scan; a pairwise row-repeat check, cubic) from my guard check; the auditor found both with callgrind.
- Shared, immutable (ground) nodes need a rule for every path a private node meets them: bind, link, poison and failure each got it wrong once (CP4 B2, CP5 B3, CP7 N2). A private class copies a ground node's content (`adopt`) and is never linked under it.
- Unification that links structures before their children leaves cycles and links behind a failure: the occurs check must detect any cycle on its path, and a failure poisons only the nodes that close one (two review rounds poisoned too much or too little; Elm's later errors are the oracle).
- Walk deep spines (call chains, arrow chains, `::` patterns) iteratively from the start; stack hops leave frames uncounted and fail in debug builds.
- A variable-free type should be ground the moment it is built (annotations) or generalized (definitions): copying it per use made a DAG of 20 lets exponential.
- A test that compares only through its chapter's phase hides a later disagreement: freezing raised one test to Types and showed the declined recursive-group accident. Raise a test's phase only where nuni agrees.
- When a fix is superseded by a redesign, check its test still reaches the bug (one no longer did); re-plants are how to find out.
- Regenerate artifacts from a script only after re-reading what the script writes: rerunning it brought back two patches I had deleted.


## Lessons — milestone 5
- Bound everything a diagnostic prints per occurrence, in nodes and bytes, and charge it to the budget: messages grew to 462 MB, then (capped by nodes) 60 MB on one long name.
- Snapshot what unification compared before it links two structures: a failed `expect` read the merged roots and printed one type twice.
- A "fix later" for a complexity bug is a claim like any other: the logged fix for rows of anything was unsound. Derive the bound (each kid's last relevant row) and test the shadowing case it must keep.
- Hash maps over short similar keys need a hasher whose low bits vary (std slots by them): FxHasher put 20,000 literals in 10 slots. Rotate in `finish`; keep raw bits for top-bit tables.
- A refactor that reorders a walk changes what a spent budget reports: state it and pin it with a test (the Patterns scan).
- Backfill sweeps read commit bodies and check the tagged test was added by the named commit: subjects alone missed two verdict bugs and misattributed a third.
- Persistent harness output is written staged and renamed; every run is under a timeout.
- Exact-output harness tests need each new summary line (twice: the first-error counter, the patterns sanity line).
- Judge scaling on instruction counts (fixed costs hide n²), and A/B under one load against the previous tag (machine drift read as regressions at M4).
- Re-plant each mechanism of a fix on its own, and regenerate patches after cleanup and guard reshape the code: the reduced M5-CP3-F1 test passed with the relevance bit gone, and only the corpus (98 modules) noticed. Reduce from the real module's shape, not a guess at it.

## Lessons — milestone 6
- Measure before planning a performance milestone: the spike's wall-clock split (load, parse waves, finish, exit) decided the order; the risk rule written earlier had it backwards.
- Time the real thing: validate every timed run (exit code, output digest) and pin every tool to the same code (exact-version work copies, one home per tool and project), or a failure times as a fast pass.
- A pool's concurrency tests must make workers race: inputs past the spawn threshold, and an assertion on the thread count they got; inject panics inside each pool's own bookkeeping, not between pools.
- A thread is not free: gate worker starts by queued work, and A/B the small workloads after any scheduling change (+5–17% from thread starts alone).
- SMT siblings cost more than they add on this workload: default to physical cores.
- Map every architecture workload to a generator by reading the generator, not its name (the List chain had none).
- Output through a stream type: a closed pipe ends output quietly, any other write error is reported and fails (two acceptance rounds: a panic, then silence).

## For E6 (from the E3 plan's closing check)
- Inference's expansion of local aliases (`annotation_type` → `alias_type` → `annotation_type`, `nuni_types/src/infer/annotation.rs`) takes no depth: `f : A100000` over a 100,000-alias rename chain would overflow the stack and abort past `catch_unwind`. A missing bound, not a cut: give it `MAX_TYPE_DEPTH` (aliases counted, as the builder from E3) and a `Limit`.
- Found at E3 CP4: inference converts an imported alias's body from depth 0 wherever the alias sits (`import_alias` and `import_value` pass 0 to `import_type`), and measures no annotation's total depth: `port out : A -> Cmd msg` with `A` 9,999 arrows keeps a 10,000-deep type with no Types `Limit` (canonicalization's builder reports the Names one). Pass the position down, as the builder does, so inference's and the builder's measures agree.

## Lessons — E3 (vocabulary)
- A plan's recovery or truncation rule must be read off the producer's code, not assumed: the E4 plan's first recovery model matched nothing the parser builds (three critics), and E3's port test assumed inference cut where it converts from depth 0.
- Every check gets a mutant that removes it alone: dropping the builder's up-checks, then copy's two, passed every test until a test per clause was written; a taint no mutant could observe was dead logic and went.
- A signature change in a planted file breaks the plant silently: after any change to a file a plant or re-plant patches, `git apply --check` every patch before the review (CP3's limit-place, CP4's alias-type).
- Choose the traversal direction from the layout before writing a matcher: on a postorder array with subtree sizes only right-to-left steps are O(1); a left-to-right claim needs a buffer or a side array.
- The full suite runs `--release`; a debug-only failure (the elmo decoder's stack) stays invisible until someone runs README's `cargo test` — run the debug suite once per milestone.
- Re-measure a lone A/B outlier alone before acting: s5-chain-8x's +6.8% was −0.6% and −1.8% on re-runs.

## Lessons — E2 (seams)
- When a component reuses another's results to answer one question, ask which of those results the question invalidates: the session trusted verdicts the check computed with the old module in place (CP3 B1, a stand-in reaching itself).
- Write the equivalence test with the refactor: `Session` against `check` on the same text (tests/session.rs) caught what purity alone, which only compares accepted analyses, could not.
- Make a regression test sensitive before trusting it: the first transitive-case test passed with the fix disabled; break the fix and watch each test fail.
- Never edit sources while a full suite runs: doctests compile last, after the first test result appears (CP4's suite failed on CP5's half-written edits).
- Policy split across phases belongs in one module of small functions (`decide.rs`): the old scheduler re-derived "does it wait" in three places and per edge.
- A planned `pub` that no outside caller needs is a cost, not a feature: the cleanup found every caller going through `Session`.
- Fuzz targets read their fixtures from the vendored prelude, never a cache that may be absent: two targets degraded silently without it.

## Lessons — E1 (the safety net)
- Prove each planted class reaches output before trusting a snapshot: the first alias plant was clean because nothing recorded interfaces, the only place aliases live.
- A scripted edit must fail when it matches nothing, rustfmt's reflowed lines included: a CP1 fix was reported done and never applied.
- Give a patched tree its own target directory: a shared one let a plant's binary stand in for HEAD's.
- Settle a persisted format's every rule before recording it (variable numbering, field order, what is memoized and capped): reviewers found the digest's numbering contradicting itself twice.
- Log a size rule's measurement per format: a set 9% under the limit crossed it when the format grew (fuzz, format 2).
- Run a re-plant's patch against its new test before re-pointing it: two of six bugs show in no output and keep internal tests.
- One function per policy, then delete the copies: recheck's acceptance rule lived in three places, determinism's comparison in two.
- A harness command never skips: exit 2 "cannot judge" for every missing input, and a test pins it.
- Size a close's fuzzing to what the milestone changed (owner): E1 spent 6 of its 9 close hours fuzzing code it did not touch.

## M2 checkpoint 4 (module structure)
- N2 (for M3/M4): `tests/conformance/grammar/kernel-effect-module` matches the oracle at Names only because nuni reports UNSUPPORTED for the custom type, while Elm rejects for missing effect-manager functions. When sema handles custom types, nuni needs Elm's effect-manager checks for this test to keep passing.

## M2 CP6: views, driver, projection
- N2: nothing checks that every `SyntaxKind` has an `ast` view; add a kind-to-view test when the next kind is added (CP7 recovery may add none).

## M2 CP7: recovery and robustness
- N4: I9 drops every diagnostic at the first token after the mutated declaration, in both trees; the item-tree comparison covers swallowed or split items. Count how often the exclusion fires and print it with the kept/erroneous line.

## M3 CP2: dependencies and IR
- N3 (for M4): `nuni_side::to_raw` gives `nuni:Internal.BadExtension` for a record whose extension resolves to another record; the oracle side (`elmbin::to_raw_in`) merges the fields. When M4 freezes row-unified records, flatten the same way, or Gate B reports false mismatches.

## M3 CP3: driver
- N2 (part): the harness's "dependency … but Elm built it" mismatch (`run.rs` `compare_project`) has no test; add one with a fixture whose dependency nuni rejects.
- N5: cycle members carry no diagnostic, so `nuni check` prints `A: import cycle` without the cycle. Add an Imports-phase diagnostic (or `ProjectResult` project errors) listing Elm's `BP_Cycle` members.
- N1: an interner overflow in phase 2 panics instead of a `Limit` (unreachable in practice).

## M3 CP4+5: environment, exports, declarations and types
- N2 (done at E3 CP4: the I5 depth with one `Limit` per builder, no false BAD_PORT; the memo keeps no taint, see the E3 plan's CP4 amendment): `TypeBuilder` turns a type past depth 1,000 into `Error` with no `Limit` (the architecture's type-term limit is 10,000, with `Limit`); a port behind a deeper alias chain would get a false BAD_PORT. Give it the I5 limit and a diagnostic; the alias-expansion memo (`TypeBuilder::expanded`) is keyed without depth, so a cut-off `Error` must not be reused at a shallower depth (cache the limit with it).
- N5: done in part (own tokens without a vector, the import scope without per-name lists); the rest (`ty()`'s child vectors, ID collects) measured nothing on the guard workloads and is deferred to the full pass (perf-log, guard audit O3).

## M3 CP6: expressions, patterns and Check R
- N2: `run::unjudged` reaches its fixed point with one pass per newly unjudged module: O(n²) on a long blocked chain sorted against its import order. Walk nuni's resolved import graph in topological order instead.

## M3 CP7: corpus, negative suite, ledger and spec
- N1: `judge_ledgered` counts an oracle "not compared" line as the disagreement that justifies an entry (nesting-limit needs that: nuni's `Limit` is not comparable), so an oracle timeout would hide a stale entry. When an entry is not about limits, require a mismatch line for it.

## Acceptance (milestone 3), deferred
- R1 (with CP3 N5): an import cycle prints `A: import cycle` on stdout and nothing on stderr; Elm shows the cycle path. Add an Imports-phase diagnostic on each member naming the cycle (Elm's `BP_Cycle` order).
- R3: `check` judges every module under the source directories, so an unimported broken module (rtfeldman/elm-css's `DEPRECATED/Css/File.elm`) exits 1 where `elm make` on the entry points succeeds. Documented in the README; consider `--entry` (Elm's reachable set) when `main` checks arrive (M5).
- R4: through Types, an uncovered construct reads `error [types 3009] … does not cover yet` and `rejected (types)`, like a real type error. Milestone 4 removes it; until then, consider a distinct verdict word.

## M4 CP1: contract and recheck skeleton
- N4 (for CP5, done in CP5: ground pairs and extension fills memoized, substitutions binary-searched): recheck's `scheme_eq` walks every use's whole scheme type (a fresh memo per use, no identity shortcut for ground parts, no ground pairs shared across uses, as the plan specifies). Fine at CP1; `mm-types` and the imported 5,000-field workloads need it.
- N5 (for CP5, done: conformance types/effect-module and effect-module-wrong-on-effects): `Hir::effect_cmd`/`effect_sub` have no test yet (an effect module needs kernel-package parse options); add one with CP5's effect-module typing.

## M4 CP2 (expressions), round 1
- B1 class-named union parameters instantiated without their class: fixed (`Class::of_name` per parameter; conformance ctor-class, ctor-class-mismatch; spec types.ctor).
- B2 constructors with alias or record arguments poisoned their arguments: canon marks such uses uncovered until CP4/CP5 (conformance ctor-alias-argument, ctor-record-argument).
- B3 I6 per form: `no_form_cascades_a_poisoned_child`, checked to fail when poison stops unifying silently.
- B4 kernel references: conformance types/kernel-reference, spec types.kernel.
- N1 walks index children instead of collecting them. N2 recheck checks inst arguments against quantifier classes; `poison_free` (gate and corpus) for modules inference ran on. N3 help, README and canon docs updated. N4 I6 restated in the architecture. N5 corruption tests for a `case` branch, a constructor row (short and wrong) and a class.
- Round 2: approved. N1/N2 (two displaced doc comments) fixed.

## M4 CP3 (patterns and let), round 1
- B1 mixed groups in Elm's order (`recDefsHelp`), at the top level too: fixed; conformance let-group-annotated-last, group-annotated-last, let-group-sibling-polymorphic; the late escape is a unit test. Plan contract amended (CP3 amendment).
- B2 the scope of a top-level body includes its group's unannotated members (and annotated bodies see only their own type, in `let` groups too): fixed, corruption test.
- B3 under-generalization of `let` locals checked against the scope: fixed, corruption test on a local with no uses.
- N1 the escape crash: ledger it in CP6 next to the non-record extension crash, with a test (open, for CP6).
- N2 `use_local`/`instance` allocate per use (as `use_scheme` did since M1): for the M4 guard optimize pass (open).
- N3 RTV scope extended in place, not cloned: fixed. N4 `case` branch patterns indexed: fixed. N5 I6 cases for list and `as` patterns, destructuring and annotated `let`: added.
- Round 2: approved, no further findings.

## M4 CP4 (records), round 1
- B1 an alias expansion shared module-wide leaked through a record-alias constructor: annotation arrows and tuples are nodes (ground when variable-free); a non-ground expansion is shared only within one definition's annotation, never into expressions. Sema test.
- B2 a failure against a ground node left the private side linked under it, unpoisoned: against a ground side the link comes after the children succeed (as Elm merges). Sema test, checked to fail without the fix.
- B3 freezing records was quadratic (96% in `freeze` on rec-ext): per segment over the frozen rest, memoized. Perf log corrected.
- N1 the both-sides-unique merge no longer rebuilds segments (the larger side's row is the merged one). The plan's "merge charged by the smaller side" holds per merge in segments of the larger row; a row built by many disjoint merges grows in segments (`f r = [ r.f0, … ]` over ~330 unannotated accesses reaches the work limit; Elm is quadratic there too, `gatherFields`). Accepted as an adversarial shape under I5 (open: bound the segment count in the guard optimize pass).
- N2 a field written twice through an extensible alias: Elm accident, logged; ledger in CP6 (open).
- N3 record literal and update fields constrained in name order: fixed.
- N4 rows sharing a tail: Elm hangs, nuni stops at the depth limit; logged, sema test.
- Round 2: approved, no further findings.

## M4 CP5 (imports, ports, effects, the whole language), round 1
- B1 the per-use budget: each converted imported node adds 64 × (1 + its children) to the allowance (walks follow edges: a record's fields may share one variable). Driver test (3,000 fields × 20 uses accepts); workload `rec-imported-poly-*` ends Accept, time proportional to the instantiated size (311 / 1,138 / 4,421 ms: 5 / 20 / 80 M fields copied).
- B2 `cmdMap`/`subMap` checked with rigid `a`, `b` (Elm's `checkMap`): a monomorphic map is a Types error where Elm crashes; driver test, logged in elm-legacy-decisions.
- B3 a failure between two shared ground types: the use's own node linked under one is re-pointed to a fresh `Error`; driver test with `[ a, b, b ]`.
- N1 debug assertion: two ground nodes are never linked. N2 the CLI lists a trusted dependency module with type errors. N3 harness help. N4 the post-merge level walk stops at nodes already at or below the level.
- Round 2: B1, B3, notes approved; B2 too strict (rigid a, b rejected `(a -> a) -> MyCmd a -> MyCmd a`, which Elm accepts): now flexible a, b one level deeper, required to stay generic (`EFFECT_MAP_NOT_POLYMORPHIC`); the test has the accept case.
- Round 2 N2 (open, for CP7 I9): `poison` re-points only the node passed in; other private nodes already in a ground class keep the ground type (a repeat diagnostic, e.g. `( p == Lib.a, p == Lib.b, p == Lib.b )`).
- Round 3: B4 `stays_generic` walked without visit marks or a ground stop (exponential on a DAG alias): fixed, DAG case in the driver test.
- Round 4: approved.

## M4 CP6 (typed oracle builds and Gate B), round 1
- B1 ledger firings were counted, never shown (710 on the stripped corpus, 10 on the corpus): `corpus check` lists each (`LEDGER <id>: …`) and counts per entry; fixture test.
- B2 the text strip corrupted programs (record fields after comments, `name:` in multi-line strings): strip cuts CST `Annotation` nodes (files nuni cannot parse are left alone); tests for the shapes found.
- B3 the 3 "compiler bug" crashes were `let`-line annotations the strip missed; a recorded crash now carries the input key it was built from (stale = unbuilt) and is excused only when it matches a ledgered signature with a reduced test (`ledger::ORACLE_CRASHES`); fixture test.
- N1 rule: `nuni None` is never explained; a blocked module (either side) only behind an explained rejection. Narrowing to definitions that mismatch themselves was tried and refuted: hallelujahdrive/elm-croppie's `resultDecoder` (uses an unannotated parser group) prints right in Elm, yet its user `onResult` gets `(Result msg -> msg)` (reduced, probed with elm); the-sett/ai-search's `iterativeCostIncreasing`: nuni's type equals the pristine annotation, Elm's is too general. Spot checks agree with the reviewer's. With the CST strip: stripped corpus 10,916 modules match, 0 mismatches; firings 722 / 11 / 74 (recursive group / vector crash / `Map.!` crash, the latter with its own entry and reduced core-only test). The pristine-annotation instance check on the stripped corpus is open (CP7).
- Round 2: approved. Notes done: recursive-group `LEDGER` lines name their member; `build --variant` lists the files a stripped variant leaves as they are (10, all syntax errors for nuni and Elm alike). Elm's crash text is not deterministic (titan/elm-naive-ui: vector, then `Map.!`); both are ledgered. `Map.!` is a generic Haskell failure: the signature proves the text, only one cause is reduced (watch the count). Open for CP7: the pristine-annotation instance check, `missing_interfaces`/merge tests, nuni on crashed members.
- N3 `build_variant` bases `stripped-rewrite`'s fallback on `stripped-annotations`, as the check does. N2 facts find a definition by binary search over the sorted spans. N4 (nuni on crashed members): open, CP7.

## M4 CP7 (negative suite types stratum, I9, determinism), round 1
- B1 mutants were excused by the corpus ledger rules with no lines shown: a mutant now keeps only the firings its member's pristine sources have (`keep_pristine_firings`, unit test), the rest are mismatches; `negative check` prints every `LEDGER` line. Rerun: 0 mismatches, 10 firings (8 conformance, the elm-markup mutant's 2 = its pristine ones).
- N1 planted cascades constructed (the mutated definition judged as unrelated when its own type or diagnostics changed): types I9 786 / 1,585 caught, names 434; types I9 strips half its modules so unannotated inference is exercised (90.6% change something).
- N2 (CP5 round 2 N2) fixed: `adopt` (a private class copies a ground node's content and keeps its root) and Elm's call order (function against `p -> r`, then the argument against `p`); driver test `a_private_variable_bound_to_a_ground_type_fails_once`. Gate B unchanged on both corpora; recheck and determinism pass.
- N3 comment, N4 help text and manifest header, N5 `drop-ctor-arg` takes qualified constructors. CP6 leftovers moved to CP8.
- Round 2: approved. N1 `poison`'s ground-parent branch is unreachable: a debug assertion. N2 adopted copies are not ground, so structures over them are copied on instantiation (correct; I5 workloads unchanged: rec-imported-poly 315 / 1,148 / 4,421 ms); a `ground_eq` shortcut for equal ground records in different ranges is for CP8's budget pass.

## M4 CP8 (dump, spec, speed), round 1
- B1 the stack hop (every 20,000 levels) used 99.7% of a debug stack per step, and frames between levels went uncounted (nested `let`s around a chain overflowed): `Infer::expr` walks calls iteratively from an explicit stack; driver tests (300,000 terms; 200 nested `let`s around 19,750).
- B2 arrow chains: `annotation_type` walks the spine iteratively, past 10,000 the type-depth `Limit` (300,000 overflowed; 20,000 were cut silently by `freeze`, which now reports the cut as a `Limit`); `::` patterns iterative too (debug overflow at 300,000). Driver tests.
- F1, found on the way: with the cut reported, I9 met a mutant whose type was cyclic (`List a` cons `List a`): unification links structures before their children, and the occurs check looked only for the bound variable. It now detects any cycle on its path (and poisons the node); conformance test `types/infinite-through-structure.elm` (elm agrees: Types).
- N1 bench rerun from this tree (s5-chain 83 / 145 / 266 / 496 ms, linear); N2 CLI test for the Types default; N3 skipped candidates counted, `judge_instances` unit-tested; N4 crashed members' types checked against the pristine ones (44,748 types, 0 failures outside groups, 19 unjudged); N5 spec `types.call` states nuni's argument-by-argument order.
- Round 2: B1 a member failing after the early link left the cycle it closed (`Just v` against `Just ( "s", v )` ended `Limit` where elm rejects at Types): when two private structures fail to unify, the merged root becomes `Error` (`unify`, every link path); conformance test `types/infinite-after-failed-member.elm`. N1 a debug assertion: the freeze cut needs another Types diagnostic.
- Round 3: B1 poisoning every failed pair's merged root silenced later errors Elm reports (`( ( 1, 2 ), 3 ) == ( xs, 1 )` then `String.length xs`: one error, elm two): after a failure that followed an early link, a walk from the merged root poisons only the nodes that close a cycle (`break_cycles`); driver test `a_failed_pair_does_not_poison_a_later_use` (fails on round 2's code).
- Round 4: approved. N1 (open, guard optimize): `break_cycles` runs at every failing early-linked level on the way up (quadratic in a deep private pair, within the budget); one walk per failed `expect` from its two roots would reach every cycle.

## M4 CP9 (the suite crate and its runner), round 1
- Approved, no blockers. N1 a region worked out by hand (the stripped line count); N2 a repeated `expect`, `expect-region`, `ledger`, `blessed` or `origin` line is a parse error; N3 planted files named by their contents; N4 stale docs; N5 load-error, non-`Main` header and internal-error-without-header cases: all done.

## M4 CP10 (freeze, regressions, re-plants), round 1
- B1/B2 a deleted patch (`M4-CP5-R3-B4`, its test no longer reaches the bug) and a duplicate under an invalid ref were regenerated by a rerun of the patch script: removed, with the B4 tag. B3 M4-CP5-R2-B2 planted (rigid `a`, `b`); every M4 finding accounted for in `tests/replant/README.md`. Eleven re-plants, all caught.
- Round 2: approved; N1 (a held test needs the group in the module that differs) done.
- N1 an `expect` beyond the test's phase is refused, not frozen as the projection; N2 a held test needs an unannotated recursive group (`ill-typed-recursive-group`'s reach), else refused; N3 a header that would change the compiled module, or a region the oracle contradicts, is refused; N4 the B2 patch uses `&& false`; N5 the found-on-the-way bug is M4-CP8-R1-F1.

## M4 acceptance test
- Rejected: F1 nuni accepted an annotated definition calling itself at another instance
  (`f : a -> Int` calling `f [ x ]`, a `Nested (List a)` recursion); Elm uses the rigid type
  in its own body (an Elm accident, logged). Fixed, four conformance tests, re-plant
  `M4-ACC-F1`; two tests that encoded the old rule corrected against the oracle. F2 the I5
  DAG promise is for a ground `x_0` (a polymorphic one is the exponential case): the plan's
  wording fixed.
- Fixed: R1 past the work budget, `dump types` printed variables for types never solved (now
  `?`); R4 `dump` usage errors without a reason; R5 `nuni_parity --help` exited 2; D1 README
  status; D2, D3, R3 `--help` silent on the work budget, alias expansion and the phases not
  yet checked.
- For M5 (its error-position metrics and diagnostics appendix): R2 a mismatch with an
  annotation is reported at the definition's name, not at the expression (22 of 40 rejected
  modules in one project differ from Elm's first error), and the message names neither type.
  D4 a line over 65,535 columns is a syntax error at column 65,537, as in Elm: to document.

## Architecture plan
- Round 1 (5 lenses): 22 blockers raised, 15 distinct; all fixed, 6 cuts, 0 rejected, 1 ASK. Main changes: indexable interfaces; deterministic interner (I12); postorder CST; `Imports` phase and per-package scopes; iterative spines and I5; a driver that cannot hang; Check R; I9 defined; raw content-addressed oracle cache; `main` checked everywhere; NUL and CR facts; speed tracked from M3.
- Round 2: 8 new blockers, 6 distinct. All fixed: phase order back to `Patterns < Main` (evaluation order); interface instantiation preserves sharing; when names are interned; a project-level Gate A rule for cycles; a type-depth limit; the invocation in the cache key.
- Closing check (DRY-RUN): 5 blockers, all fixed. Verdict precedence (own syntax > own imports > cycle > blocked > internal/limit > reject > accept) and milestone projection; per-file `NameSyms` handoff; `Diagnostic.kind`; a `.elmo`-compatible Check R digest; append-only interner after phase 3. 3 cuts applied.
- ASK 1 answered: the small app is reported, not gated.
- M1 planning: the toolchain pin is corrected to `nightly-2026-11-04` (the verified build 708c94ef0; `nightly-2026-11-03` is 1c3a65069). The elm SHA-256 is of the unzipped binary.
- M1 checkpoint 4: the verdict-method risk is settled (method (b), one invocation for all modules); the Risks row is updated.
- M1 checkpoint 6: the patterns-plus-bad-`main` conformance case moves to M5, because neither phase exists in the M1 subset.
- M1 close: `ModuleSource` gains `in_source_dir` (evidence: Elm 0.19.1 rejects a headerless module in a source directory as MODULE NAME MISSING but accepts a standalone headerless file; `builder/src/Build.hs`, `LInside` vs `LOutside`). Found by the milestone 1 acceptance tester.
- M2 planning: doc comments are significant (D3); `sig_col` is a `u16` column plus a position bit; the projection covers `blocked`, `project-error` and later-phase nuni limits; the port and effect rules move into the parser; `unfetchable`, the committed registry snapshot and the corpus source path; SHA-1 for zipballs; the merge decision moves to M3. Evidence: elm 0.19.1 `Parse/Space.hs`, `Parse/Primitives.hs`, `Build.hs:574-585`, and the M2 staging spikes.
- M3 planning: `Options.through` and the richer `ProjectResult` (a dependency rejected at Types before M4 would block every importer; the harness needs each module's imports); the Check R digest made order-free (`.elmo` reorders fields, `let`s and `case` branches); dependencies load from an explicit packages root (the corpus sources are not in an `ELM_HOME`). Evidence: the M3 plan review and `AST/Optimized.hs`.
- M2 close: I5's CST depth is enforced on the tree (a post-parse height pass), not only by the parser's recursion counter, which wrapper nodes and the iterative `r.a.b` wrap escaped; D4 applied (SIMD kept); a file that is not UTF-8 is a Syntax error, as elm refuses it. Evidence: the CP7 review's 2,557-deep tree without `Limit`, `bench parse`, the M2 acceptance tester.
- M3 CP3: verdict rules 2 and 3 swapped (a cycle member with import errors is a project error: Elm checks cycles first, `tests/conformance/imports/cycle-and-missing`); a shadowed module is `Blocked`.
- M3 close: an adversarial workload of many importers of one large interface (the import scope was O(importers × interface size) and no workload had more than one user module; perf-log guard audit B1/B2); a shadowed module stays `Blocked` for parity but the CLI reports it as `not compiled` and leaves the exit code alone (elm make succeeds), and the built project's elm.json must list what `Outline.hs` requires. Evidence: the guard audit's `mm-both` scaling and the M3 acceptance tester.
- M4 planning: the typed IR gains `local_type`, `local_quant` and a quantifier pool (recheck must check `let` generalization and every local); records are canonical and the record type on access/update nodes is derived; `TypeTable` is read through a view; a fourth oracle variant, `stripped-rewrite`, keeps D12 (stripped verdicts from a build without the rewrite). Evidence: the M4 plan's round-1 review.
- M4 CP2 review: I6 restated. "No diagnostic involves a type containing `Error`" cannot hold: Elm also reports a later mismatch against a type poisoned by an earlier one, so the invariant is that unification never fails at `Error`, checked per form by tests; the debug assertion is dropped.
- M4 CP6: the corpus check reads the ledger (rules keyed by entry id, applied to corpus mismatches; a crashed oracle build recorded in the manifest), so corpus exceptions are ledgered as the conformance ones are. Evidence: Elm's recursive-group solver bug (elm/compiler#2274) and its crashes on unannotated code, both met on the corpus.
- Extension: the self-sufficient suite (owner). Round 1 (ARCHITECT, DRY-RUN, VERIFIER, FAILURE-MODES): 20 blockers, 7 distinct, all fixed; 2 ASK answered and LOCKED (elm/core and elm/json vendored as fixtures; `bless` with a reason); the bank spike deferred to the M5 plan. Changes: `nuni_suite` (what outlives the harness: runner, comparator, loader, generators); `freeze` writes the reference into every module, `expect-resolved` too, regions only where nuni agrees; re-plants as patches written with each fix; an M7 mutant gate; `frontend-parity` at M7, `elm-parity` with the deletion.
- Round 2: 6 new blockers, all fixed: the loader reads an `elm.json` subset; headers removed before compiling (regions relative to them); `freeze` never rewrites a frozen line; drivers of the oracle-free checks in `nuni_suite`. Cuts: review history here, Check R rules to the M3 plan, verified facts to M1, oracle cache and manifest to M2.
- Closing check (DRY-RUN): 2 blockers, fixed: the mutant gate compares everything on harness inputs (corpus-fed checks too, `nuni_driver` mutated) with all four layers on suite inputs; the loader reads dependency names. Owner: divergence is mostly additive, so `blessed:` cites an `elm-legacy-decisions.md` entry and new-feature tests say `origin: nuni`.


## M5 CP1 (the split), round 1
- B1 the typing walk indexed the store's arrays (the plan: no module mixes layout with the walk): accessors added, the solver modules' direct access stated (amendment). N1 a test that the comparison feeds the first-error counter; N2 the re-plant log replaced by a post-commit run (12 caught); N3–N5 doc fixes. Round 2: approved.
- After approval the full suite caught six harness tests comparing exact summary output without the new counter line; updated.

## M5 CP2 (recovery), round 1
- B1 a broken union declared first took its constructor and type names from the clean declarations after it (a spurious `DUPLICATE_CTOR`/`DUPLICATE_TYPE`, and uses bound to poison): values, types and constructors now share one claim rule (`Claim` in `nuni_canon`), the per-table `seen` sets dropped; regress test `a_broken_item_declared_first_does_not_take_a_clean_items_names` (red without the fix). N1 the syntax-mode Names sanity counted raw diagnostics (every mutant adds a Syntax one): now resolutions or Names diagnostics, 87.4% changed. N3 stale scheduler comment; N4 the indented-first-token leftovers were not flagged (`end_item`; test); N5 `check` help states recovery and hidden modules.
- Round 2: approved (N1 help wrapping fixed). Full suite: 54 binaries pass.
- N2 (open, for CP5's I9 over all phases): the syntax mode mutates only value bodies; broken unions and aliases (where B1 was) need a mode whose referrers are type-level (uses of the type or its constructors).

## M5 CP3 (exhaustiveness), round 1
- B1 two of the four skip cases could not fail (an error pattern and a broken union's constructor became rows of anything, exhaustive either way): five cases, each reporting an error without its skip; mutation of the taint, poison-family and disagreement checks each red. The error-pattern arm duplicated the taint check (an error pattern is always typed `Error`) and the matrix's poison check duplicated the group check: both removed, the matrix asserts it. N1 the no-`Limit`-after-an-earlier-error rule tested. N2 (rows of anything copied into each present constructor's matrix: 2nw cells, a `Limit` where Elm accepts on an adversarial case): fixed in the M5 guard (B1, each kid's last relevant row). N3 accepted.
- Round 2: approved (N1 the `Limit` test counts only Patterns' limits). Full suite (release): 54 binaries pass.
- Open, pre-existing (M4), for the M5 cleanup: the debug build fails `elmo::tests::nesting_up_to_the_limit_decodes_and_beyond_it_is_an_error` (stack overflow): `Decoder::expr_inner`'s debug frame is about 16.6 KB, so 64 MiB holds about 3,900 of the 20,000 levels `MAX_DEPTH` allows. The gates run `--release`; the README's `cargo test --workspace` is a debug build.

## M5 CP4 (`main`), round 1
- B1 the definition-line name rule took any name after a broken annotation (`f : a -> b c` was named `c`: a spurious `names 3001` for uses of `f`, and a real undefined `c` hidden): the token counts only when it repeats the annotation's name; regress tests in `views.rs` and `nuni_types` (red on the old rule). N1 `facts` names a nameless definition `?` (`NO_NAME` in `nuni_ir`); N2 a definition's harness span starts at its annotation; N3 every `main` is checked (a clean one after a broken one); N4 an unannotated type-error test; N5 the help's default tested.
- Round 2: approved. N1 (accepted): neither type-error conformance test can fail without the poison skip (a Main error beside a Types one changes neither verdict nor first error); the unit case `main = nope` is the one that can. Full suite (release): 54 binaries pass.

## M5 CP5 (negative strata and I9), round 1
- Approved, no blockers. N2 three rewrapped `//!` lines past 100 columns, fixed. N3 (noted): `narrow-wildcard` on a variable the body uses gives a Names mutant; sanity is 81.7%, so only a reseed would need it.
- Open, N1: the Patterns and Main I9 runs plant no diagnostic cascade (0 of 0): their diagnostic comparison is exercised only by the probe's keep check (and by the shared code's 1,586 cascades in the Types run). A second probe the mutated definition can make redundant would show it bites directly.
- After approval the full suite caught `negative_check`'s exact summary missing the patterns sanity line (as at CP1: exact-output harness tests need each new summary line); fixed. Full suite (release): 55 binaries pass.

## M5 CP6 (positions and messages), rounds 1-3
- B1 the mismatch message was built after unification had linked two private structures, so it printed one merged type twice (`List Int` vs `List Int`): the innermost failing pair is noted before linking (`note_conflict`); CLI regress test. B2 messages printed whole types (n² bytes for n uses of an n-field record: 462 MB from 214 KB), then, capped by nodes, whole names (60 MB from 73 KB): `display_type_within` bounds nodes and bytes, `freeze` charges the work budget; regress test with both shapes. N2 count corrected, N3 the appendix test checks phases, N7 the amendment. Round 3: approved. Full suite (release): 55 binaries pass.
- Lesson: anything a diagnostic prints per occurrence must be bounded by a constant (nodes and bytes), or output grows with occurrences × size (I5).
- Open: N1 a failing branch of an annotated `if`/`case` with a non-ground result poisons the annotation's result, hiding later branches' errors (Elm checks each against a fresh copy); N4 Elm passes any expectation into a `let` body, not only an annotation's; N5 record mismatches print the leftover rows, not the field's name; N6 the message's freeze could stop at the display limit (it spends budget on the whole type).

## M5 CP7 (the bank), rounds 1-2
- B1 `bank` wrote programs in place and kept any existing directory, so a run killed by its timeout left a partial program every later run kept: `stage_then_publish`, a killed run's stage cleared (`bank_command.rs`). N2 `each_program_is_its_generators_output`; N3 the loader check covers the bank; N4 docs; N5 the oracle judges in a directory named by the program's hash. Round 2: approved; its N1-N4 fixed (stage cleanup only of `.stage-` directories, `test_cases` skips hidden entries, one FNV-1a in `nuni_base::hash`, a doc reflow). Full suite (release): 59 binaries pass.
- Lesson: persistent harness output is written staged and renamed (`write_atomic`, `stage_then_publish`), never in place, since every run sits under a timeout.
- Open: `make`'s drop and mismatch paths have no test (it needs an oracle fault hook); no generated program has hit them.

## M5 CP8 (backfill and freeze), rounds 1-2
- B1 the `(..)` bug was tagged with the expressions fix (649ffa6) on the exposing-list test, and the sweep (subjects only) missed e9a9db7 (exposing lists) and 30d68ab (`a .| b`): retagged, the sweep redone over commit bodies (4b06678, d36d36b: harness). N1 a stale `regress:` dropped; N2 aa48e73 tagged with why it no longer reaches a verdict; N3 two reasons added; N4 the refreshed re-plants' run kept. Round 2: approved. Full suite (release): 59 binaries pass.
- Lesson: a backfill sweep reads commit bodies, not only subjects, and checks that each test it tags was added or changed by the commit it names.

## M5 acceptance test
- ACCEPT, no failures. Fixed: README's status, `check` and negative-suite lines (D1, D3); `nuni --help`'s first line (D2) and its recovery promise, now conditional on the imports being accepted (D4, the R1 behavior, which matches Elm); `--through` with an unknown phase lists the phases (R5, CLI test).
- Open, R1 (with D4): a syntax-broken module whose import is rejected reports only its syntax error, silently; a note saying its other errors are held back would explain it.
- Open, R2: one problem reported twice: `main = … main` gives `names 3004` and `main 6003` (BAD MAIN could skip a `main` canonicalization already reported as cyclic); `case 1 of` then a column-1 branch, and an empty file, each give two syntax errors at one place.
- Open, R3: BAD FLAGS says "JSON cannot carry this type" without naming the inner type (`Char` inside `List ( Int, Char )`); `payload_ok` could return the offending type.
- Open, R4: `blocked` names no blocking import; `--help` does not define `blocked` or `import cycle`.
- Open, R5 (rest): `nuni_parity run` without `--project` prints only the help; with a missing directory it reports an oracle setup failure.
- D5 (noted): the `main` rules live in chapter 04 (modules), as the plan put them; the appendix links them.

## M6 CP1 (releases and the bench harness), rounds 1-2
- B1 nuni runs counted at any exit code (an input error or panic would time as a fast pass): only 0 or 1 with setup's record, setup validated the same way, a record with no module accepted refused. B2 `--project` with an unknown name measured nothing and exited 0: refused, listing the names. N1 a CLI byte test at every `--jobs`; N2 stderr kept beside stdout and quoted in errors; N3-N5 help, doc, commit checked before measuring. Round 2: approved. Full suite (release, oracle required): 60 binaries pass.

## M6 CP2 (mega), round 1
- Approved, no blockers. Fixed: N1 work copies and homes built from an earlier mega of the same snapshot are refused (modules hash and installed versions checked against the current mega, in setup and bench); N2 `--elm-home` made absolute; N3 a test of ranges that share no version; N4 a project-level report naming a vendored file drops its package; N5 README and the kernel-author rule stated.

## M6 CP3 (trace, baseline, scaling), rounds 1-2
- B1 the architecture's List chain (100,000 definitions, each wrapping the last in `List`) had no generator: `w3-chain` is chained lambdas, mislabelled in the script. Added `listchain` (linear, `limit` at every size). N1 serial phases report busy = wall; N3 scaling.sh requires one verdict set per family and exit 0 or 1; N4 the CLI tests clear `NUNI_TIMINGS`; N2 rebutted (the trees and sources move into the results before `finish`). Round 2: approved.
- Lesson: map every architecture workload to its generator by reading the generator, not its name.

## M6 CP4 (one pool, pipelined discovery, parallel loading, panics), rounds 1-2
- B1 the read-once test could not fail (tiny modules: one worker, and a second parse overwrote silently): the crawl asserts parse-once, the test pads its importers past 64 KiB. B2 the never-hang guards had no test that could fail (the phase-2 panic fires between the pools): `crawl_panic` and `schedule_panic` inject in each pool's bookkeeping; without either guard the test hangs and fails (worktree mutations). N1 one wake per queued job; N2 a panicked module's source matches its tree; N3 the loader's first-error order recorded; N4, N5. Round 2: approved.
- Lesson: a concurrency test must make the workers race: size its inputs past the spawn threshold and assert the thread count it got.

## M6 acceptance test
- REJECT, round 1: F1 `nuni check DIR | head` panicked on the broken pipe (exit 101; older than M6: `println!` since M1). Fixed: one `Output` closes a stream whose reader is gone and the command keeps its exit code (`a_reader_that_goes_away_ends_output_not_the_exit_code`). Fixed too: R2 `-j` is an unknown option; R4 `nuni_parity run` refuses repeats; R5 bench names the repository root; D1 README status; D2 `NUNI_TIMINGS` in the README and `--help`; D4 the help says small phases use fewer threads.
- Open, R1: an import cycle prints `import cycle` / `blocked` with no diagnostic naming the chain (Elm reports IMPORT CYCLE with the modules); since M3.
- Open, R3: `nuni --version extra` is "unknown command"; D3 a project with no modules checks silently.
- Round 2: F1 holds. F2 (new in the F1 fix): every write error was taken for a closed pipe, so output to a full disk vanished with exit 0. Fixed: only a broken pipe closes a stream quietly; any other write error is reported and exits 2 (`output_that_cannot_be_written_is_an_error`, /dev/full); verified by hand for check and --version, both streams. Open: R6 a repeated `nuni_parity run --project` is "unknown argument"; R7 harness usage errors print the whole help.

## Architecture plan, notes moved out of its Review history (2026-11-29)
- M5 CP1: `nuni_sema` split into `nuni_canon` and `nuni_types` (owner's decision; Components, Interfaces, D1); type construction and the payload rule moved to `nuni_ir`.
- M5 cleanup (OPEN, M5-D1): `nuni_types::check` takes canonicalization's diagnostics; the split had left three callers each deciding the no-`Limit` rule; `TypesInput::canon_errors` is gone.
- M6 plan (OPEN, M6-D4): the speed bar timed against 0.19.1–0.19.3; the risk rule's order changed to scheduling and the serial stages first.

## E1 CP4: found while planting changes
- For E5: a syntax-rejected `type type alias R` (tests/bank/mutants/1-232) leaves a union in the module's interface whose name is not a symbol of the session (`u32::MAX - 1`); `Interner::resolve` panics on it. Importers cannot name it, but nothing should carry an unresolvable symbol: give a nameless declaration no interface item, or `NO_NAME`. Then narrow `nuni_suite::snapshot::name_of`'s `<no name>` to `NO_NAME` alone, so a new stray symbol panics instead of hiding.

## E3 CP2: found while running the suite in debug
- Pre-existing (master d1cdd44 too): in a debug build, `nuni_parity`'s `elmo::tests::nesting_up_to_the_limit_decodes_and_beyond_it_is_an_error` overflows its 64 MiB `on_big_stack` thread (the decoder recursion at `MAX_DEPTH` 20,000 needs more than ~3.3 KB per level unoptimized), aborting the whole test binary. Every gate runs `--release`, so it never showed; but README's `cargo test --workspace` aborts. Parity-only code (deleted after formatter parity): for E8 either make the decoder's frames smaller or iterative, or run that test's decode on a stack sized for debug.

## E4 Lessons
- Compare every workload against the previous milestone tag, not only between this
  milestone's variants, and include a broken module (w1-broken-1000, an S5 shape with a broken
  declaration): a root flag "the tree has errors" slowed every accessor of a broken file +45%
  and only the guard audit saw it. Facts about a node belong on the node.
- Split hot helpers that hold a fast check and a fallback: inline fast path, `#[cold]` or
  `#[inline(never)]` slow path (`expect` +208M on the corpus, `shape::nodes` 63 against 17
  instructions per call until split). `impl Fn` against `fn` pointers measured the same.
- Decide regressions by instruction counts (`perf stat`); wall clock moves 2-3% between
  builds of the same code and more under load.
- `tree.diagnostics` is moved out by the driver: never a signal for anything.
- Before restructuring, add a test with independent expected values; a test comparing a
  function with itself (the long-line column test) cannot catch a wrong rule.
- For pure refactors the self-snapshot, the negative check and fuzzing answered every
  equivalence question; four binary differentials found nothing they had not.
