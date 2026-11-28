# Milestone 4 — Types and the typed IR

## Goal
Every corpus module gets elm 0.19.1's verdict and every top-level value (ports and effect
functions too) the same normalized type (Gate B), on the corpus and the annotation-stripped
corpus; accepted modules pass an independent recheck (I7); `dump types` shows every expression.

## Scope
- **Builds:** whole-language inference; the complete typed IR (amended `nuni_ir` contract);
  `nuni_recheck`; typed oracle builds (`rewrite-exposing`, D12's fallback) and the stripped
  variants; Gate A and B through Types; the types negative stratum; I9; ledger; spec chapter.
- **Extends:** `dump types --expressions`; the defaults of `nuni check` (Names → Types) and
  `corpus check` (Syntax, capped at Names → Types, cap lifted); `DEPENDENCY_CEILING` to Types
  (dependencies are type-checked); `analyze_no_panic` through Types with recheck.
- **Not in scope:** exhaustiveness and `main` (M5); message wording; any language change.

## Current state
- `nuni_sema/src/infer.rs` (M1): level-based HM over `parent`, `level`, `content`; Elm's
  classes and meets (`Type/Unify.hs`); occurs check at bind; the work budget
  `64 × (exprs + anns + pats) + 100_000` and `MAX_TYPE_DEPTH` (I5); poison `Error` (I6),
  written into both roots by `expect` and by `Error` unification; annotated definitions
  generalized from their annotation (bodies checked against skolem copies); an unannotated
  definition used inside its own SCC group gets no `inst` row. It fills `expr_type`, `pat_type`, `inst` for
  the M1 subset; other forms make a definition `Def::unsupported` (one Types UNSUPPORTED,
  M3-D5). `Content::Con(TyCon)` is 20 bytes (`TyCon` is four symbols).
- `TypedIr` (`nuni_ir`): `expr_type`, `pat_type`, `def_scheme` (top level only), `inst`.
  `LetDef` binds a local with no `PatId`; record and `as` patterns bind locals directly; the
  HIR does not record an effect module's `MyCmd`/`MySub` unions (canon only checks them).
- `TypeTable`: `TypeNode` children in `Vec`/`Box`; `intern` clones each node into its dedup
  key; children precede parents in every table. `TypeBuilder` (`types.rs`) can produce
  `Record { ext: Some(<any type>) }`, and cuts off at depth 1,000 to `Error` with no `Limit`,
  its memo ignoring depth (review-log M3 CP4+5 N2). `nuni_side::to_raw` gives
  `nuni:Internal.BadExtension` for a record extension that is a record (M3 CP2 N3).
- `nuni_recheck` returns `NotImplemented`. Gate B runs only in `nuni_parity run`; `corpus
  check` refuses `through >= Types`; a failed rewrite build marks every module Excluded (new
  oracle variants leave cached entries valid: the key includes the variant's name).
- Elm facts (0.19.1 source): a kernel reference is `CTrue` (`Type/Constrain/Expression.hs:49`);
  `.elmi` keeps only exposed values (`Elm/Interface.hs`); ports and an effect module's
  generated `command`/`subscription` are in the saved environment (`Type/Constrain/Module.hs`
  `letPort`, `letCmd`, `letSub`), and `constrainEffects`/`checkMap` check `init`, `onEffects`,
  `onSelfMsg`, `cmdMap`, `subMap`; a typed `let` quantifies only the annotation variables no
  enclosing annotation binds (`Constrain/Expression.hs:555-558`, RTV); a destructuring `let`
  generalizes (`constrainDestruct`, `:511-522`); shared record fields unify in byte-wise name
  order (`Type/Unify.hs:618-657`); a non-record extension crashes elm (`Type/Type.hs:413`).

## Design
### Inference (`nuni_sema::infer`)
Accepts and rejects what `Type/Constrain/*.hs` and `Type/Solve.hs` do, with direct
level-based solving (D6):
- **Expressions:** `if`, `case`, `let` (SCC groups, generalization per group at the `let`'s
  level), tuples, lists, records (literal, access, update, accessor), negation, operators
  through their function's scheme, union and record-alias constructors, kernel references (a
  fresh variable per use).
- **Annotated `let`s (Elm's RTV):** an annotation variable an enclosing annotation already
  binds is that annotation's rigid variable, not a new quantifier; only the others are
  quantified.
- **Patterns:** every form. A destructuring `let` generalizes each bound local on its own
  (its quantifiers are the generic variables of its own type, in first-appearance order).
- **Records** are rows. Shared fields are unified in field-name order: the module's field
  symbols get a per-session rank by string, computed once after the phase-2 merge (the interner
  is then read-only) and passed to sema in `ModuleInput`; union-find rows stay sorted by rank,
  so the merge is in name order with no sort per unification (I12). A merge is charged by its
  smaller side: fields of the larger side not shared are referenced as pool sub-ranges (found
  by binary search), never copied. A failed record unification reports every mismatched field
  sorted by name. A record extension that is not a record or variable is a Types error at the
  alias application (where Elm crashes; ledgered).
- **Ports** take their annotations. **Effect modules:** the HIR records the manager's
  `MyCmd`/`MySub` unions (a `nuni_ir` addition); `command : MyCmd msg -> Cmd msg` and
  `subscription : MySub msg -> Sub msg` are generated, and `init`, `onEffects`, `onSelfMsg`,
  `cmdMap`, `subMap` are checked against `constrainEffects`'s shapes (Types errors).
- **Imports** instantiate from the interface's `TypeTable` through a memo keyed by (import,
  `TypeId`). Parts that reach no quantified variable ("ground") are converted once per module
  and shared; parts that reach a quantifier are copied per use, and every use gets its own top
  node. **A shared ground node is never written:** unification links the other side to it,
  two shared nodes are never linked (the same (import, `TypeId`) is equal in O(1), others are
  compared structurally modulo aliases, charged to I5, failing without links), and poisoning or
  `Error` unification re-points the use's own (private) node to a fresh `Error` (Elm copies per use, so one bad use must not leak
  into another definition). A debug assertion checks it.
- **Budget (I5):** allowance = the architecture's formula + the distinct imported `TypeId`s
  reached (once per module) + the non-ground DAG size of each instantiated type (per use,
  precomputed per interface `TypeId`); row-merge steps and copies count as work.
- **Errors:** Types `Error` diagnostics, one stable code per Elm error kind (mismatch,
  infinite type, rigid escape, bad class, effect shape, bad extension, …), our own wording.
- `TypeBuilder` gets the I5 type-term limit with a `Limit` diagnostic; its alias memo never
  reuses a cut-off result at another depth.
- Deleting `Def::unsupported` also deletes `codes::UNSUPPORTED`, canon's `unsupported_at` and
  `ann_in_subset`, the driver's `limits.rs` test of it, and the subset sentences in the CLI
  help (`main.rs`) and `README.md`.

### Types (`nuni_ir`) — amends the architecture's Types and Typed IR sections
- **Records:** every table record is flat; its `ext` is a `Var`, `Error` or absent, never a
  record or alias (fields gathered through the extension chain and aliases, as Elm's
  `variableToCanType`). `freeze` and `TypeBuilder` produce it; a debug assertion and recheck
  enforce it; `to_raw` relies on it.
- **Equality modulo aliases:** dense class IDs (`u32`) per node of a module's table, computed
  in `nuni_ir` in one bottom-up pass hashing (tag, child classes), an `Alias` taking its
  `actual`'s class. No nodes are added; interface tables are not classed.
- **Reads go through a view:** `TypeTable::view(id) -> TypeView<'_>`, whose children are
  `args: &[TypeId]` (applications, tuples, alias arguments) and `fields: &[(Symbol, TypeId)]`.
  Storage holds them in typed pools; no consumer names it.
- **Schemes:** one representation everywhere, `Scheme { quant: Range, ty }`, each table's
  owner (typed IR, interface) holding its quantifier pool. `freeze` gives each skolem the
  `TypeId` of its quantifier, so a body's type and its scheme's type are comparable directly.
- **Typed IR additions:** `local_type: IndexVec<LocalId, TypeId>` (every binder: `let`
  definitions, destructured locals, record and `as` patterns) and `local_quant:
  IndexVec<LocalId, Range>` (empty for monomorphic binders). `inst` rows exist for every use
  of a generalized definition or local (values in scheme order, constructors in union or alias
  parameter order, ports in annotation order); an annotated one has a row in its own group too
  (polymorphic recursion), an unannotated one used in an unannotated member of its own group
  has none and equals the binder's type (inside an annotated member's body, checked after the
  unannotated members are generalized, a use is an instance with a row; CP3 amendment); no rows for kernel references or zero quantifiers. A field access's or update's record type is the
  `expr_type` of its record child, not stored again.

### Recheck (`nuni_recheck`, I7) — `recheck(&TypedIr, &DepInterfaces) -> Result<(), Vec<RecheckError>>`
Independent of `nuni_sema`. `DepInterfaces` includes the module's own interface. Rules, per
node, from recorded types only:
- calls, lambdas, `if`, `case`, records, lists, tuples, patterns: the local typing rule;
- a `Local` use equals its binder's `local_type`, through its `inst` row when the binder is
  generalized; a global use equals its scheme under its `inst` row (row length equals the
  quantifier count), compared by a structural walk across the two tables, memoized per use on
  (scheme, module) `TypeId` pairs (ground pairs shared across uses), `Alias` followed to
  `actual` on both sides; nothing is interned;
- every definition's body type equals its scheme's type; a scheme's quantifiers are exactly
  its generic variables, none free in a binder's type in scope at the definition;
- records canonical; walks carry visit marks and the type-depth bound.
A recheck failure in the gate is a mismatch line (exit 1), not only a unit-test failure.

### Harness (`nuni_parity`)
- **Typed corpus builds:** `corpus build` adds a `rewrite-exposing` build per member;
  D12's per-module rewrite fallback replaces "every module Excluded"; `corpus check` runs
  through Types.
- **Stripped corpus:** `stripped-annotations` (verdicts; nuni checks exactly these bytes,
  edited in memory) and `stripped-rewrite` (types), both in the cache key (amends the
  architecture's variant list). Elm rejecting a stripped module is a verdict to match.
- **Gate B** compares every `Interface.values` entry (ports and effect functions too) on
  modules both sides accept; a ledgered rewrite failure compares exposed entries only.
- **Negative suite, types stratum:** operators that break types, not names (swap arguments,
  change a literal's kind, drop a record field, wrap in a list, drop a constructor argument),
  100 mutants each, with the 15% rule at Types; `negative check` is judged through Types.
- **Ledger seeding** (architecture M4): `elm-0.19.2-zero-based-regions`, 0.19.1 bugs fixed in
  later releases and in Zokka's `FIXED_BUGS.md` that the corpus or tests reach, and the
  non-record extension crash, each with a test.

### CLI
`dump types --expressions`: one line per expression, ordered by start, then end descending
(outer first), then `ExprId`; `LINE:COL-LINE:COL TYPE`, variables named per line; `--json`
gives `{"start": {"line", "col"}, "end": {"line", "col"}, "type"}`. The default stays one
line per definition.

## Data layout
- **Union-find** (delegated decision): `parent`, `level`, fixed-size `content`; `TyCon`s
  interned per module to a `u32`; arguments, record fields (by field rank) and an alias's
  arguments and `actual` in one side pool; a ground bit (skipped by `occurs`, `generalize`,
  `instantiate`); generation-stamped walk marks. No allocation per variable or per use.
- **`TypeTable` storage:** typed pools behind the view, `TyCon`s once per table, dedup with no
  cloned key (std only, no `unsafe`); the CP1 spike (M4-D5) chooses the node layout.

## Invariants & verification
- **I5, I6:** extended to every form. Must end `Accept` with no `Limit`: the local and the
  imported 5,000-field workloads (a closed and an extensible alias; `f : Big.R -> Big.R`
  applied 1,000 times plus 1,000 `r.fK` accesses), `mm-types`, and DAG-shaped
  let-polymorphism from a ground `x_0` (`x_0 = "s"`, `x_k = ( x_(k-1), x_(k-1) )`, 20
  levels; from a polymorphic `x_0` such as `1` or `\a -> a` it has 2^k distinct variables,
  the exponential case, and may end `Limit`). Every other adversarial
  workload: linear, within I5, `Limit` allowed (W2 and W3 keep their verdicts; the doubling
  form `f_k x = f_(k-1) (f_(k-1) x)` reaches depth 2^20 and hits the depth limit).
- **Shared nodes (CP5 tests):** a definition misuses an imported ground function, or meets two
  imports' ground types that mismatch below the top; a later definition with a planted error
  still reports it, and its types are unchanged and contain no `Error`.
- **I7:** recheck in the gate on every accepted module, and in `analyze_no_panic` (raised to
  Types) on every accepted input; a mutation test corrupts one recorded type per node kind
  and per scheme (drop a quantifier, add an environment variable) and requires failure.
- **I9 for types:** 2,000 local mutants; definitions outside the mutated one and its
  dependents keep their types; a planted Types error in an unrelated definition; at least
  15% of mutants must reach Types and change a Types diagnostic or type.
- **I8, I12:** the determinism test adds the types-stratum mutants and a planted record
  mismatch whose outcome depends on unification order (`{ b : x, a : x }` against
  `{ a : Int, b : String }`, field names whose string order differs from symbol order), under
  four or more seeds; switching unification to symbol order must make it fail.
- **Conformance:** `tests/conformance/types/*` per spec rule, including RTV in both
  directions, a polymorphic destructuring `let` (`let (f, _) = (identity, 0) in (f 1, f "a")`),
  a non-record extension, and a kernel effect module with a wrong `onEffects` (review-log M2
  CP4 N2).

## Performance workloads
W1–W3, S5, `mm-*`, noredink-ui, plus the new workloads under I5 above and `mm-types` (200
modules each using 50 values of one module with large record types). Budgets: inference near-linear in HIR nodes; instantiation linear in distinct `TypeId`s once
  per module plus non-ground parts per use; row merges linear in the smaller side; no
  per-variable or per-use allocation. Full-check ratio logged.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M4-D1 | Union-find arrays, interned `TyCon`s, one side pool, ground bit, shared ground nodes never written | `Vec` per variable; copying ground parts per use | no per-variable allocation; cheap closed types without Elm's per-use copies leaking errors | OPEN |
| M4-D2 | Error kinds mirror Elm's, own wording | Elm's messages | wording is not gated | OPEN |
| M4-D3 | Stripping removes `let` annotations too, cutting nuni's CST `Annotation` nodes | top level only; a line-based text strip | principal types everywhere; top level only left `let` annotations naming removed variables (elm crashed on 229 members); the text strip corrupted records, strings and `let`-line annotations (CP6 review B2) | DECIDED (CP6) |
| M4-D4 | Dependencies checked through Types | trust Elm's build | a nuni bug in a dependency is visible | OPEN |
| M4-D5 | `TypeTable` read through a slice view over typed pools | `Vec`/`Box` nodes | consumers stay valid when storage changes; rule: CP1 swaps storage behind the view for interface types and measures W3, noredink-ui, `mm-*`; a denser node layout lands in M4 if it wins beyond 2x noise, else in the full pass | OPEN |
| M4-D6 | Shared record fields unified in name order, via a per-module field rank | symbol order; sorting per unification | I12 at no per-unification cost | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| Elm's solve order picks a different first error. | Positions are a metric. If the first-error mismatch rate exceeds 20% of rejected modules, align `let` and `case` constraint order with `Constrain/Expression.hs`. |
| Whole-project `exposing (..)` rewrites fail on many members. | CP6 starts by counting rewrite failures the pristine build does not have; the per-module fallback handles them; any left are ledgered, never silently Excluded. |
| Alias residue in `.elmi` against nuni's `Alias` nodes. | `normtype` expands on both sides; any residue is a normalization rule with a test. |
| Type-checking dependencies costs every check. | Measured in the gate; if the 10x target loses its 2x headroom, the architecture's rule applies (interface instantiation, inference allocation, then scheduling). |

## Checkpoints
1. **Contract and recheck skeleton.** The `nuni_ir` additions (`local_type`, `local_quant`,
   pooled schemes, effect unions), the view, canonical records, class IDs; recheck for the M1
   subset; the M4-D5 spike. Accept: recheck passes on M1-subset corpus modules and fails on
   every corrupted node and scheme kind.
2. **Expressions.** As in Design. Accept: conformance tests per form; I6 per form; recheck
   covers them.
3. **Patterns and `let`.** Every pattern; `let` generalization, RTV, destructuring
   generalization. Accept: as CP2, plus the RTV and destructuring tests pass and the
   over/under-generalization mutants fail recheck.
4. **Records.** Rows with field rank and smaller-side merges, access, update, accessors,
   extensible annotations, record-alias constructors, the bad-extension error. Accept: as
   CP2; the local 5,000-field workload ends `Accept`, linear, no `Limit`.
5. **Imports, ports, effects, the whole language.** Per-import memo, ground sharing with
   never-written shared nodes, the per-use budget; ports; effect modules; `Def::unsupported`
   deleted; dependencies through Types; `analyze_no_panic` through Types. Accept: elm/core,
   json, html, browser, virtual-dom type-check; the imported 5,000-field workloads (closed and
   extensible) and `mm-types` end `Accept`, linear, no `Limit`; the shared-node test passes;
   Gate A through Types on the corpus.
6. **Typed oracle builds and Gate B.** `rewrite-exposing` corpus builds with the per-module
   fallback; the two stripped variants; Gate B on corpus and stripped corpus; the ledger
   seeded. Accept: Gate A and Gate B 100% on both, exceptions only ledgered; rewrite failures
   0 or ledgered.
7. **Negative suite, I9, determinism.** Accept: 0 mismatches; both 15% rules hold; a planted
   cascade fails I9; the order-dependent record mismatch is identical under every seed and
   fails with symbol-order unification.
8. **Dump, spec, speed.** `dump types --expressions`; `docs/spec/06-types.md` with the
   inference rules; workloads; the full-check ratio. Accept: spec coverage 0 problems;
   budgets met; ratio logged.
9. **The suite crate and its runner** (architecture D20, added at close). `nuni_suite` takes
   the header format (with `expect-region`, `regress`, `blessed`, `origin`; a header in any
   module of a test), the normalized-type printer, parser and comparator, the instance check
   and type and digest extraction from `nuni_parity`; header blocks are removed before both
   sides compile; the loader and the vendored prelude (`tests/prelude/`); the runner checks
   nuni against every header with no oracle. Accept: the runner passes on every conformance
   test; a planted wrong verdict, type, digest and region each fail it; the loader builds the
   same `Project` as `nuni_elm_project` for every test; conformance, negative and corpus
   checks unchanged (the oracle re-runs once over the conformance tests).
10. **Freeze, regressions, re-plants.** `nuni_parity freeze` writes the reference answers
   into every conformance test (architecture, "Conformance tests"; a line it would change is
   reported, never rewritten); M4's frontend bugs get `regress:` lines on the tests that
   reproduce them; `tests/replant/<ref>.patch` for each, with a check that every patch
   applies and fails its test. Accept: every test frozen and passing the runner; a second
   `freeze` changes nothing; every re-plant applies and fails its test.

## Amendments
- CP1: M4-D5's spike measured no win beyond 2x noise for flat `TypeTable` storage (perf-log,
  M4 CP1): the view stays, the storage stays `TypeNode` until the full pass. A record built by
  merging an extension carries `written_ext` (part of the node and its dedup key, ignored by
  equality and printing), which the port check reads as extensible, across interfaces too
  (Elm checks payloads on pre-solve types; conformance `names/port-extensible-*`). The gate
  and the corpus test recheck accepted modules only: inference poisons just the two roots of
  a failed unification (fixture `m4-annotation-mismatch`).
- CP3: a group mixing annotated and unannotated definitions is checked in Elm's order
  (`recDefsHelp`): annotated headers, then the unannotated bodies, their generalization, and
  only then the annotated bodies, which see the unannotated members polymorphically (the M1
  top-level order was the reverse: a wrong reject, and an unsound accept through a late
  escape). A `let` annotation variable that escapes is a Types error (`ESCAPED_TYPE_VARIABLE`)
  where Elm crashes; a local's quantifiers are recorded at its group's generalization. Recheck
  checks a `let` local's quantifiers in both directions against the binders in scope.
- CP5: dependencies are analyzed through Types and *trusted*: Elm built every dependency, so
  a dependency module's own Types errors do not reject it (they stay among its diagnostics;
  the corpus test `dependency_types` keeps such modules to known Elm accidents, today one:
  an ill-typed unannotated recursive group Elm accepts, ledgered `ill-typed-recursive-group`,
  decline-bug). The gate and the corpus recheck skip modules with Types errors. `corpus
  check --through types` compares verdicts only (Gate A) until CP6's typed builds; a ledger
  test is judged only through its own phase. Rows: a field repeated through an extension
  keeps its outer occurrence (`gatherFields`), in unification, freezing, quantifier walks and
  recheck. A destructuring generalizes each bound local's own type (a constructor's argument
  is not reachable from its union's type). `link` gives the root the lower level. Recheck
  memoizes ground pairs and extension fills across uses and binary-searches substitutions.
- CP6 ledger seeding: `elm-0.19.2-zero-based-regions` needs no entry. 0.19.2 made regions
  zero-based internally and its JSON regions came out one lower, but elm/compiler#2359
  (merged before 0.19.3) restored 0.19.1's output byte for byte, and the oracle is 0.19.1
  anyway. Zokka's `FIXED_BUGS.md` lists two code-generation bugs (HTML string escaping, tail
  calls through closures), which a frontend does not reach. The seeds are the 0.19.1
  accidents this milestone found, each with a test: the non-record extension crash, the
  escaping `let` annotation, the monomorphic effect map, the field written twice through an
  extension, and the ill-typed recursive group.
- CP6: corpus builds of `rewrite-exposing`, `stripped-annotations` and `stripped-rewrite`
  (`corpus build --variant`); 0 rewrites break a project, but exposing everything leaves 17
  modules (86 stripped) without an interface (ambiguous names in importers): D12's
  per-module fallback rebuilds each with only it rewritten (files whose header names another
  module skipped). M4-D3 decided: stripping removes `let` annotations too (top level only left
  annotations naming removed variables, and elm crashed on 229 members), by cutting the CST's
  `Annotation` nodes up to the definition's name (a line-based strip corrupted record types,
  multi-line strings and annotations on the `let` line: review B2). The ledger applies in
  the corpus check: `ill-typed-recursive-group` (elm/compiler#2274) covers definitions in
  unannotated recursive groups (top-level or `let`), definitions referring to them
  transitively across modules, Elm rejections inside them, and the modules they block (Elm's
  types are no oracle there; recheck covers nuni's); `unannotated-oracle-crash` (11 members,
  `Data.Vector` index) and `unannotated-oracle-crash-map` (74, `Map.!`) cover the stripped
  members elm crashes on (`<variant>-crash` in the manifest with the input key; only the
  ledgered crash texts; each with a reduced core-only test where elm crashes and nuni
  accepts). A ledger test is judged only through its rules' phase. `corpus check` lists and
  counts every firing. Gate A and Gate B: corpus 13,927 modules match (10 firings), stripped
  corpus 10,916 (722 recursive-group firings, 85 crashes), 0 mismatches and 0 not compared on
  both.
- CP7: the types stratum (`swap-args`, `literal-kind`, `drop-field`, `wrap-list`,
  `drop-ctor-arg`, seeds 13–17, 100 each): the oracle rejects 94.8% at Types; `negative check`
  judged through Types (Gate A: mutants have no typed build) with the corpus's ledger rules on
  mutants (a syntax mutant of elm-markup leaves `Mark.Edit`'s Elm bug in place); 0 mismatches,
  every stratum's 15% rule holds. I9 for types shares the Names test's body
  (`tests/locality`): 2,000 local mutants, other definitions' Types diagnostics, digests and
  types unchanged; 84.8% change a Types diagnostic or a type; the planted cascade (a changed
  referrer judged as unrelated) is caught. I12: `types/record-field-order.elm` makes the
  unification order observable (a third field binds a parameter's type before or after the
  failing one); the determinism test, now over the types mutants too, fails on it when fields
  are ranked by symbol (checked by a temporary switch, reverted). A diagnostic naming the field
  would need no such device (M5's error messages).
- CP7 review: a mutant keeps only the ledger firings its member's pristine sources have (the
  rules explain Elm bugs left in place, never the mutation's change), and `negative check`
  lists every firing. I9's planted cascades are constructed: each mutant whose mutated
  definition's own type or diagnostics changed is judged again without skipping it, and must
  be caught (Types: 786 type and 1,585 diagnostic cascades; half the modules stripped of
  annotations, so unannotated inference is exercised). I6: a private class never links under
  a shared ground node (it copies the node's content, `adopt`), and a call constrains the
  function against `p -> r` before the argument against `p` (Elm's `constrainCall`), so a
  failing argument poisons its own class: one error where nuni reported two
  (`( same p a, same p b, same p b )`). Moved to CP8: the pristine-annotation instance check
  on the stripped corpus, `missing_interfaces`/merge tests, nuni on crashed members.
- CP8: `dump types --expressions` (text and JSON); `nuni check` and `corpus check` default to
  Types. Spec: the inference rules for literals, variables, lambdas, calls (Elm's
  `constrainCall` order), operators, top-level groups, infinite types, error poisoning and
  record unification, 14 new conformance tests (276, all matching elm). Workloads
  (perf-log CP8): all linear or within I5; two fixes, both with driver tests: inference moves
  to a fresh stack every 20,000 nested expressions (an operator chain of 200,000 terms
  crashed), and generalization makes a definition's variable-free structure ground (the
  20-level DAG `x_k = ( x_(k-1), x_(k-1) )` ended `Limit`, now Accept in 4 ms; from
  `\a -> a` it is exponential, `Limit`). Full-check ratio 17% of elm's cold build on
  noredink-ui. CP6 carry-overs: nuni checks the members elm crashed on (internal errors
  count; fixture test); `missing_interfaces` unit test; the pristine-annotation check on the
  stripped corpus: each of the 676 exempted types must be at least as general as nuni's
  pristine type (Gate B-checked), 0 failures outside recursive groups, 7 inside (a group
  stripped of annotations is monomorphic, so a member may be legitimately less general than
  its annotation: rluiten/trie, mdgriffith/elm-codegen; unjudged lines).
- CP8 review: spines walked iteratively in inference (architecture, "Spines"): calls (an
  explicit stack, `constrainCall`'s order), type-arrow chains (past 10,000 a type-depth
  `Limit`; `freeze` reports its cut-off as one), `::` patterns; driver tests in debug and
  release (a stack-hopping first fix was rejected). The occurs check finds cycles closed
  through a link of two structures (`elem :: after` with both `List a`: a cyclic type,
  silently cut, found by I9 after the cut began reporting; conformance test). `check`'s
  Types default has a CLI test. The annotation check counts skips, covers every type of the
  members elm crashed on (44,748 checked), and leaves unjudged a less general type in a
  recursive group or in what uses a specialized member (pure, tested `judge_instances`).
- CP8 review rounds 2–3: when two private structures fail to unify after their early link,
  a walk from the merged root poisons the nodes that close a cycle, and only those, so a
  cycle cannot outlive the failure and every other part keeps its type, as in Elm
  (conformance and driver tests).
- CP9–CP10 (architecture D20, at close): freeze adds types or digests only when no verdict
  changes and nuni agrees with the oracle at the new phase, so a declined Elm accident beyond
  a test's phase is held, not frozen (`names/top-level-cycle-through-lambda`); digests are
  compared without surrounding whitespace and only for the definitions the harness compares.
  Eleven re-plants; the M4 bugs without one are listed with reasons in `tests/replant/README.md`.

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES, DATA-LAYOUT): 18 blockers, 9 distinct, all fixed;
  1 cut, 2 spikes folded into rules. Changes: scheme rules in recheck; canonical records; the
  view; the per-import memo and I5 budget; typed corpus builds, two stripped variants (D12);
  ports and effect modules in Gate B; name-order field unification; ledger seeding.
- Round 2 (fresh critics, same lenses): 11 blockers, 6 distinct, fixed; 2 cuts; 1 spike (Elm
  crashes on a non-record extension: legacy log, ledgered). Shared ground nodes never written;
  slice view over typed pools; Elm's RTV; per-local destructuring generalization
  (`local_quant`); named Accept workloads, per-use budget, smaller-side merges; ordered plant.
- Closing check (DRY-RUN): 3 blockers, fixed: annotated definitions keep `inst` rows in their
  group; shared ground nodes are never linked to each other; the field rank is per session.
- blueprint final
