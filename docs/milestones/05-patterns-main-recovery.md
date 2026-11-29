# Milestone 5: exhaustiveness, `main`, recovery

## Goal
Every phase Elm checks is checked: patterns (exhaustiveness and redundancy) and `main`, so
Gate A holds through `Main` on the corpus, the stripped corpus and the full negative suite. A
file with a syntax error still gets its other declarations named and typed, and reports all
their errors (S3). Before that, `nuni_sema` is split so inference cannot see syntax. The suite
gains its bank and the regressions of M1–M3.

## Scope
- Builds: the crate split (`nuni_canon`, `nuni_types`); recovery past syntax errors in the
  driver and canonicalization; exhaustiveness (`Patterns`); the `main` checks (`Main`);
  literal values in HIR patterns; the negative suite's patterns and `main` strata; I9 over
  every phase; per-phase error-position counts and the annotation-mismatch position; the
  bank's first generators; spec chapters 07 (patterns), 08 (evaluation, informative) and the
  diagnostics appendix; `nuni check` defaults to `--through main`.
- Not: diagnostics after a syntax error are compared with nothing (Elm stops at the syntax
  error; the verdict stays `reject syntax`); speed gates (M6); the M7 gates; alias-preserving
  types (a metric; assigned to M7 in the architecture). `Nitpick/Debug.hs` runs only under
  `--optimize`: out. Dependency packages stay checked through Types (`DEPENDENCY_CEILING`).

## Current state
- `nuni_sema`: `canon/` (syntax to HIR; the only user of `nuni_syntax`), `infer.rs` (3,000
  lines), `types.rs` (`TypeBuilder`, `tycon`; only `nuni_base`, `nuni_ir`), `lib.rs`
  (`analyze`, `Import`, `ModuleInput`, `default_imports`, `field_rank`, `interface`). The port
  payload rules (`payload_ok`, a Names `BAD_PORT`) are in `canon/decls.rs`.
- Users of `nuni_sema`: the driver, `analyze_no_panic` (calls `analyze` on every input), the
  `nuni_parity` and `fuzz` manifests, the crate-graph test, docs (`nuni_ir`, `nuni_recheck`,
  conventions, architecture Components and layer 4), eleven of twelve re-plant patches.
- A syntax-broken module is decided `reject syntax` in phase 2 and analyzed on the `extra`
  queue against no imports, keeping only Limit and Internal (`schedule.rs`).
- `PatKind::Literal` has no value; `Interface::unions` lists every union's constructors.
- Nothing raises `Patterns` or `Main`; the title table already maps all six of their Elm
  titles. `nuni check` and `CHECKED_THROUGH` stop at Types. nuni's first error is the first
  `Error` of any phase (`runner.rs`, `run.rs`).
- The negative operators are in `nuni_parity/src/corpus/negative.rs`. About 195 corpus source
  files define `main`, most annotated (552 more are negative-suite copies).

## Design
### The split (owner, 2026-11-28; architecture M5)
- `nuni_ir` gains `TypeBuilder`, `tycon` and `Import` (type construction over `TypeTable`,
  and the import record both halves read), and the port and flags payload predicate in an
  `elm_compat` module (parity scaffolding, deleted with it).
- `nuni_canon`: default imports, canonicalization, its diagnostics; depends on `nuni_base`,
  `nuni_syntax`, `nuni_ir`. `canonicalize(&ModuleInput) -> (Hir, Vec<Diagnostic>)`.
- `nuni_types`: inference, exhaustiveness, the `main` checks, interface extraction,
  `field_rank`; depends on `nuni_base` and `nuni_ir` only. `check(Hir, &TypesInput) ->
  ModuleOutput` (module, file, interner, canonical name, imports, field rank, `through`);
  `ModuleOutput` as today. The driver calls `canonicalize` then `check`; `analyze` goes.
- The crate-graph test allows exactly these edges, and `nuni_recheck` may depend on neither
  `nuni_canon` nor `nuni_types`.
- Inference becomes a module tree in `nuni_types`, by job: the store (union-find arrays and
  scratch: the only code that knows the layout), unification, rows, generalization and
  instantiation, the typing walk over expressions, patterns and groups (Elm's constraint
  generation; D6 stands), imports, freezing. Names are the implementer's; no behavior change.

### Recovery past syntax errors (S3)
- The parser sets a flag bit (`Node.flags`) on every top-level node (header, import,
  declaration) in which it reported an error, the trailing `Error` node counted in its item;
  one `nuni_syntax` predicate reads it for the driver and `analyze_no_panic`. A module is
  *analyzable* when no header or import node is flagged; a non-analyzable one is analyzed as
  today (no imports, only Limit and Internal kept). A syntax-broken analyzable module has its imports resolved in the wave loop like any other's,
  and the crawl follows them; a module reached only through broken modules is analyzed but
  flagged hidden in its `ModuleOutcome`, so records and CLI output leave it out (Elm never
  reads it; only dependency modules can be hidden). The broken module stays
  decided `reject syntax` in phase 2, so importers are `Blocked` at once and it is never a
  cycle member. Its analysis is queued when its last import finishes, and runs only if every
  import finished `Accept`; an unresolved import counts as not `Accept` (no panic, no new
  diagnostic), and then the module keeps its syntax and import diagnostics. The pool's exit
  condition counts queued analyses.
- A flagged declaration keeps its slot: a definition
  with the poison body and scheme; a union with its type and constructors bound to poison;
  an alias as poison. It adds no diagnostic, and uses of its names add none (I6).
- Verdicts are unchanged (rule 1). I9 covers the other phases of untouched items.

### Exhaustiveness (`Patterns`; D11; `Nitpick/PatternMatches.hs`)
- In `nuni_types`, after inference, over the HIR: every `case` (a branch no value reaches:
  `REDUNDANT PATTERN`; else missing branches: `MISSING PATTERNS`, at the `case`), and every
  function, lambda and `let` destructuring pattern (`UNSAFE PATTERN`). As Elm, at most one
  error per pattern group: the first redundant branch, else the missing ones. Constructor
  sets from the union (local or `Interface::unions`); one constructor for tuples (by arity),
  records and unit; lists as `[]` and `::`; literals as infinite sets.
- A pattern group whose patterns' types contain `Error` (a per-`TypeId` taint flag, one
  forward pass over the frozen table), or whose heads disagree in any column the exploration
  reaches (two unions, two tuple arities, literal kinds, a literal and a constructor), is
  skipped, its partial results dropped: no diagnostic. A constructor of an erroneous union is
  a poison pattern. Patterns and Main still stop at
  the I5 budget, but raise no `Limit` in a module that already has a Names or Types error
  (verdict rules 5–6).
- Algorithm: usefulness (Maranget 2007) computing every row's reachability in one
  exploration (as rustc's `rustc_pattern_analysis`), rows grouped by head in one pass, on an
  explicit stack (no recursion per element of a spine); work charged to I5.
- Witnesses: at most four, in constructor declaration order, in Elm's pattern syntax.

### `main` (`Main`; D19; `Optimize/Module.hs:180-270`)
- In every module with a top-level `main`: its type, aliases expanded, must be
  `VirtualDom.Node a` or `Platform.Program flags model msg` (`BAD MAIN TYPE`), `flags` a valid
  payload (`BAD FLAGS`, the shared payload predicate); `main` in a recursive group, including
  a self-recursive one, is `BAD MAIN`. A type containing `Error` passes. In `nuni_types`'
  `elm_compat` module, each with a `DiagCode`.

### HIR patterns (amends the architecture's HIR section)
- `PatKind::Literal(PatLit)`, `PatLit::{Int(i64), Char(u32), Str(u32)}`: `Int` is Elm's
  wrapping 64-bit value (hex and decimal of one value are equal); `Char` and `Str` index one
  per-module `Hir` byte pool holding exactly the `ES.String` Elm's parser builds
  (`Parse/String.hs`, `ES.fromChunks`), deduplicated by kind and bytes in first occurrence
  order, so two IDs are equal exactly when Elm's literals are (`'A'` and `'\u{41}'` differ;
  logged in `docs/elm-legacy-decisions.md`). `PatKind` stays at most 16 bytes.

### Harness and metrics
- Gates, the negative suite and the frozen suite (`CHECKED_THROUGH`) run through `Main`; a
  test citing no rule (the bank) is checked and frozen through `CHECKED_THROUGH`, and `freeze`
  takes such tests; `main` rules use the `main.` prefix (chapter 04, modules).
- nuni's first error is the first `Error` diagnostic of the verdict's phase (both sites;
  CP2). Every check prints, per phase, how many rejections match Elm's first error (CP1).
- An annotated definition's mismatch is reported where Elm reports it: parameters are checked
  against the annotation's argument types first, then the body against the result type,
  passed down into `if`, `case` and `let` branches as Elm's `TypedIfBranch` and
  `TypedCaseBranch` (M4 acceptance R2). Mismatch messages name both types.

### Bank (architecture: Program bank)
- `mutate` and `mutate_names` move to `nuni_suite` unchanged; `nuni_parity` calls them.
- Generators in `nuni_suite`, from recorded seeds: `types` (definitions over records, unions,
  `let` and annotations, about half with one planted type error), `names` (scopes, imports and
  exposing lists with planted unknown, ambiguous and shadowed names) and `mutants` (the
  negative operators over the bank's own `types` and `names` programs). `nuni_parity bank
  <generator> <seed> <count>` writes into `tests/bank/`; `freeze` freezes; programs the oracle
  crashes on or a ledger rule touches are dropped. Spread rule as the architecture; at most
  5,000 programs and 20 MB.

## Data layout
- Pattern matrix: cells `(PatId or WILD, list offset)` in one flat array with a fixed width
  per matrix, each row led by its origin cell (the group's row and a relevance bit) for
  per-row reachability, frames on one explicit stack over one scratch arena (no per-row or
  per-level allocation; no synthetic HIR patterns).
- A per-module head table, per `PatId` (aliases resolved), built once: family and tag (a
  list literal its length), the arity per family and tag, so the hot loop reads one compact
  entry. Grouping by head is linear, with nothing
  observable (witness order, the redundant branch reported) depending on hash or symbol order
  (I12); scratch is reset in time proportional to what was used.
- No other core structure changes.

## Invariants & verification
- Gate A through `Main` on the corpus and the stripped corpus: 0 mismatches.
- Negative suite through `Main`, two strata appended (existing lines unchanged). Patterns:
  `drop-branch`, `narrow-wildcard` (a `_` or variable pattern becomes one constructor of its
  union), `repeat-branch` and `subsumed-branch` (insert, before the last branch, a branch
  that earlier ones cover), 300 mutants, at least 15% rejected at Patterns. `main`: if at
  least 100 compiled corpus members define `main`, `main-body` (delete `main`'s annotation and
  replace its body with a value of another type), 100 mutants, at least 15% rejected at Main;
  otherwise hand-written conformance tests.
- Oracle-free property test (layer 1): on generated matrices over small unions, tuples,
  lists and literals, the one-pass algorithm agrees with a direct quadratic implementation
  of the textbook definition (usefulness of each row against the rows before it;
  exhaustiveness as usefulness of a wildcard row) on the first redundant row and on
  exhaustiveness.
- I6 tests per skipped shape (ill-typed columns, poisoned patterns, a poisoned `main`).
- I9 over all phases: a driver mode that keeps syntax-broken mutants, Patterns and Main
  probes (a Main probe only in modules without `main`), and the mutated item has no
  non-Syntax `Error` its pristine version lacked. I12's seed diff also on the patterns
  stratum.
- Robustness under a timeout: a broken module in a would-be cycle; a broken module importing
  a blocked one; a broken one-module application (it still reaches elm/core); a broken
  module importing a module nothing else imports (analyzed, absent from the output). `analyze_no_panic`
  keeps its fixed elm/core interfaces and calls `canonicalize` and `check` directly, applying
  the analyzable rule; the driver's new path is covered by these cases and the corpus and
  negative runs.
- Conformance: every rule of chapters 07 and 08 and every `main` rule; literal escapes
  against the oracle (one per rewrite Elm's parser makes: `'` in strings, raw newline and CR
  in `"""`, `"` in a char, `\u{…}`); the patterns-plus-bad-`main` case; S3's file.
- Regressions: M1–M3's from Lessons and fixing commits (`regress: <hash>`); M5's with
  re-plants.

## Performance workloads
- `case` of 20,000 branches (constructors, `Int`, `String` literals; all distinct, and with
  repeats): linear or n log n. Many small `case`s after one 20,000-branch `case` (scratch
  reset). A `case` over a 5,000-constructor union nested in a tuple.
- `::` chain and list pattern of 100,000: within I5, no overflow.
- Every earlier workload within noise of its guard result; the split neutral.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M5-D1 | `nuni_canon` and `nuni_types`; the driver calls both; type construction in `nuni_ir` | an `analyze` facade; `nuni_canon -> nuni_types`; copies | The boundary enforces "inference sees no syntax"; type construction is what `nuni_ir` already holds | OPEN |
| M5-D2 | Exhaustiveness over the HIR in `nuni_types`, reading types only for error taint | over the typed IR; in `nuni_canon` | Elm's check reads only the canonical module; taint keeps it off ill-typed code | OPEN |
| M5-D3 | One-pass usefulness with per-row reachability | Elm's per-branch `isUseful` (quadratic) | The 20,000-branch workload | OPEN |
| M5-D4 | Patterns and Main per group, skipping ill-typed or poisoned ones | everywhere; only type-correct modules (Elm) | S3 wants all errors; skipping removes cascades and verdict hazards | OPEN |
| M5-D5 | A broken item keeps its slot, bound to poison | drop it; stop at syntax errors | Locality (I9), S3, stable definition indices | OPEN |
| M5-D6 | Literal keys: `i64`, and Elm's escaped text in a module pool | decoded values; session symbols | Elm compares escaped text; phase 3 cannot intern | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| The new driver path (resolving a broken module's imports, its delayed analysis) hangs or drops diagnostics. | The robustness cases above under a timeout; corpus and negative runs at CP2. |
| An Elm exhaustiveness rule differs from the textbook (negative `Int`s, record patterns, aliases of unions). | Conformance tests per case against the oracle; a quirk is copied and logged. |
| The annotation-position change moves first errors that matched. | Per-phase counts with and without it at CP6; keep it only if exact matches rise. |
| Too few compiled corpus members define `main`. | The decision rule: hand-written tests. |
| Moving the mutation operators changes their output, invalidating cached oracle builds. | A test that the first 50 mutants of every `negative.toml` line hash the same before and after. |
| Fresh oracle builds for the strata and the bank (3 GiB each). | `--jobs 1`, one stratum at a time, cached; never during another heavy job. |

## Checkpoints
1. **The split.** As in Design; every user of `nuni_sema` updated, the re-plants refreshed.
   Accept: all tests pass unchanged; corpus and stripped records byte-identical to M4's;
   `tests/replant/check.sh` passes; guard workloads within noise; per-phase first-error
   counter added and its counts recorded; no `nuni_types` module mixes the store's layout code with
   the typing walk.
2. **Recovery.** As in Design, with the first-error rule. Accept: `nuni check` on S3's file
   (a syntax error, a type error, an unknown name, each in its own item) prints exactly those
   three, `rejected (syntax)` and exit 1, and a CLI case shows a hidden dependency module; verdicts unchanged on the corpus
   and negative suite; the robustness cases pass; I9 in the syntax-mutant mode over Names and
   Types, 0 violations; `analyze_no_panic` 2 h, no crash.
3. **Exhaustiveness.** Literal values (canonicalization, inference, and recheck deriving
   literal types from `PatLit` on its own), the algorithm, the diagnostics, chapter 07 with a
   conformance test per rule, the property test, the I6 tests. Accept: Gate A through
   Patterns 0 mismatches on corpus and stripped corpus; conformance matches the oracle; the
   workloads meet their budgets; `analyze_no_panic` 1 h through Patterns, no crash.
4. **`main`.** The checks, spec rules, conformance tests, `nuni check` and `CHECKED_THROUGH`
   at Main (help and CLI test). Accept: Gate A through Main 0 mismatches on corpus and
   stripped corpus; each rule's tests match the oracle.
5. **Negative strata and I9.** The operators, `negative.toml` appended. Accept: 0
   mismatches over the full negative suite through Main; sanity rates met; I9 over all
   phases, 0 violations.
6. **Positions and messages.** The annotation position,
   messages, the diagnostics appendix (every `DiagCode`, Elm title, phase, meaning),
   chapter 08. Accept: counts logged with and without the change; exact matches do not fall
   in any phase; frozen regions pass.
7. **Bank.** The move, the generators, the command, `tests/bank/` frozen. Accept: `cargo
   test -p nuni_suite` runs the bank with no oracle; all three generators meet the spread
   rule (one that fails is reworked once; if it still fails, dropped with the reason, and the
   architecture amended); size within limits; the hash test passes.
8. **Backfill and freeze.** M1–M3 regressions, every M5 test frozen, M5 re-plants. Accept:
   every Lessons bug of M1–M3 with a verdict, type or digest effect has a `regress:` test or
   a reason in `tests/replant/README.md`; `check.sh` passes.

## Amendments
- CP1: `nuni_types` dev-depends on `nuni_syntax` and `nuni_canon` (its unit tests build HIR
  from source); the crate-graph test checks normal dependencies only, so the rule holds.
  `check` returned only its own diagnostics, the driver appending them after
  canonicalization's (superseded by the Cleanup amendment: `check` takes them). The first-error counter prints
  `first errors as Elm's: <phase> k/n` per check.
- CP1 (review B1): the typing walk (`expr`, `pattern`, `group`, `annotation`) reads variables
  through the store's accessors; the solver modules (`unify`, `row`, `generalize`, `import`,
  `freeze`) work on the arrays directly, as the representation they maintain.
- CP2: lexer errors flag their items too (their spans are exact), and so do depth limits;
  only the parser's own errors go through `decl_errored`, since their spans can sit on the
  next item's first token. A recovering module's interface is kept in the results (its typed
  IR names its own values through it; every importer is `Blocked`, so none reads it). The I9
  harness gained a syntax-mutant mode (`recovery_locality_syntax.rs`, 500 mutants through
  Names and Types).
- CP3: each matrix row starts with an origin cell (its group row and a relevance bit): a row
  of anything is irrelevant in a present constructor's matrix when its column lacks one, and
  a matrix with no relevant row is dropped (evidence: finos/morphir-elm `Morphir.IR.SDK.Maybe`
  spent the I5 budget, a product of its tuple components' paths; rustc does the same). The
  module's diagnostics are sorted by position (I12), so Elm's traversal order of pattern
  errors is not reproduced; the chapter states it informatively and the accident is logged
  (no `patterns.order` rule). `TypesInput` gained `canon_errors` (the no-`Limit` rule needs
  canonicalization's errors). `CHECKED_THROUGH` and the `nuni_parity` defaults moved to
  Patterns at CP3 (to Main at CP4), all from the one constant. Missing values: at most four,
  then `…`.
- CP4: HIR groups keep canonicalization's cycle test (`Hir::scc_recursive`, `Hir::recursive`)
  for `BAD MAIN`. A definition's `name_span` is its definition line's name, Elm's region for
  a definition, not its annotation's (evidence: every annotated `main` error was a line early;
  negative suite first errors as Elm's: names 400 to 497, types 68 to 69, corpus unchanged).
  `nuni_ir::elm_compat::named` is the one canonical-name comparison (ports, payloads, `main`);
  the poison-type table is computed once per module for Patterns and Main. An accepted
  `VirtualDom.Node` main has no conformance test: the prelude holds only elm/core and elm/json
  (D20); the corpus covers it.
- CP5: no `main` stratum, by the plan's own decision rule: 80 corpus package versions define
  `main` (and mutants are drawn from packages only), under 100; the 15 conformance tests of
  CP4 are the hand-written ones. The patterns stratum: 75 mutants per operator (seeds 18-21);
  `subsumed-branch` inserts an earlier branch's pattern with the last branch's body. I9's
  "changed" share counts the checked phase's diagnostics or types; Patterns and Main mutants
  change types, not their own phase's diagnostics (corpus definitions have none to lose), so
  their planted cascades are type cascades; the syntax mode's "adds nothing" check covers
  every phase after Syntax. The determinism test reads the operators' strata from
  `Operator::ALL`.
- CP6: first errors as Elm's, before / with the annotation position / with argument regions
  too (Types): negative suite 71 / 207 / 620 of 753, corpus 0 / 2 / 8 of 20, stripped 0 / 0 /
  7 of 19; conformance position differences 99 / 91 / 63, none newly differing; no other
  phase moved. Argument regions were not in the plan: a call's argument that does not fit is
  reported at the argument and a non-function at the function (Elm's `CallArg`), no longer
  from the function to the argument; kept by the same rule (matches rose). 37 regions frozen.
  Mismatch messages print the innermost pair that differs, as it was before unification
  linked it (`note_conflict`), through a scratch freeze charged to the work budget, each type
  capped at 60 nodes and about 400 bytes (`display_type_within`; review: I5); `freeze` is
  generic over its memo, a map there. The appendix is `docs/spec/appendix-diagnostics.md`,
  checked against `codes` by a unit test.
- CP7: the operators moved with their types (`Operator`, `Stratum`); the plan's "first 50
  mutants hash the same" is `mutant_hashes.rs`, recorded before the move. A test citing no
  rule is checked through the cap (it was Types), `freeze` takes such tests and the runner
  requires `-- expect:` only to run one. `mutants` draws its base programs without a planted
  error (with them, 13% were accepted). Bank: 1,200 programs (400 per generator, seed 1),
  2.3 MB, 0 dropped, 0 mismatches; frozen accepted / rejected in its phases: types 199 / 201,
  names 203 / 197, mutants 67 / 333. A generator-level check (`bank_generators.rs`) judges
  each generator's phases and spread with nuni alone, before oracle builds are spent.
- CP8: M1-M3 bugs carry their fixing commit (`regress: <hash>`): 18 conformance tests, 7 Rust
  tests, one new test (`names/qualified-unexposed`, 0c05508); the others are listed with the
  reason in `tests/replant/README.md`. M5's verdict bugs have patches (CP2-R1-B1, CP2-R1-N4,
  CP3-F1, CP4-R1-B1); CP6 moved code under three M4 patches (two refreshed, one judged by a new
  unannotated test). `check.sh`: 16 re-plants, all caught. Free-form `regress:` notes in M5
  tests normalized to review references (`M5-CP6-R1-B1`); the S3 tests cite the scenario.
- Cleanup: `check(Hir, Vec<Diagnostic>, &TypesInput)` takes canonicalization's diagnostics and
  returns them first (three callers had repeated the merge and the `canon_errors` rule);
  `TypesInput::canon_errors` is gone (architecture amended, M5-D1 OPEN).
- Guard: the row origin is an inline cell leading each row, not a parallel array (a row moves
  as one block in `copy_within`); the head table is per `PatId` with aliases resolved (it was
  per `Hir::heads` entry, with `Int` tags looked up in a map on every call: `Space::head` 12%
  of list-pattern-100000; list, `::` and s5-case workloads −8 to −9% after). The reach copies
  a row of anything into a kid only up to that kid's last relevant row (n·w cells before;
  `missing-then-wild`, `a_column_missing_constructors_is_checked_in_linear_time`).

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES, DATA-LAYOUT): 18 blockers, 9 distinct; all
  fixed. Literal keys are Elm's escaped text in a module pool (phase 3 cannot intern; Elm
  compares escaped forms); type construction moves to `nuni_ir`; recovery has one rule and a
  scheduling rule that cannot deadlock; ill-typed or poisoned groups are skipped and never
  raise `Limit`; a property test checks reachability; the first error is the verdict phase's;
  the operators move to `nuni_suite` byte-identical. 2 cuts (hash map). Current-state errors
  corrected (the fuzz target, title table, payload check, `main` counts). Direction question
  (Patterns after Types errors) decided: per group (M5-D4).
- Round 2: 7 new blockers, 4 distinct, fixed: the literal key is Elm's `ES.String`, kind in
  `PatLit`; the crawl follows a broken module's imports; the fuzz target keeps core.
- Closing check: 3 blockers fixed (parser flag bits for broken items; the bank and `main.`
  rules through `CHECKED_THROUGH`; S3 accepted on `nuni check` output).
blueprint final
