# Milestone 4 — Types and the typed IR

## Goal
Every corpus module is type-checked with elm 0.19.1's verdict; every top-level value (ports
and effect functions included) gets the same normalized type (Gate B), on the corpus and on
the corpus with its annotations stripped; every accepted module's typed IR passes an
independent recheck (I7); `nuni dump types` shows every definition and expression (S1).

## Scope
- **Builds:** inference for the whole language; the complete typed IR (an amended `nuni_ir`
  contract); `nuni_recheck`; typed oracle builds of the corpus (`rewrite-exposing`, D12's
  per-module fallback) and the stripped variants; Gate A and B through Types on both; the
  types stratum of the negative suite; I9 for types; the seeded ledger; the types spec chapter.
- **Extends:** `dump types --expressions`; the defaults of `nuni check` (Names → Types) and
  `corpus check` (Syntax, capped at Names → Types, cap lifted); `DEPENDENCY_CEILING` to Types
  (dependencies are type-checked); `analyze_no_panic` through Types with recheck.
- **Not in scope:** exhaustiveness and `main` (M5); message wording (verdicts and phases are
  gated, first-error positions a metric); any language change.

## Current state
- `nuni_sema/src/infer.rs` (M1): level-based HM over `parent`, `level`, `content`; Elm's
  classes and meets (`Type/Unify.hs`); occurs check at bind; the work budget
  `64 × (exprs + anns + pats) + 100_000` and `MAX_TYPE_DEPTH` (I5); poison `Error` (I6);
  annotated definitions generalized from their annotation (bodies checked against skolem
  copies). It fills `expr_type`, `pat_type`, `inst` for the M1 subset; other forms make a
  definition `Def::unsupported` (one Types UNSUPPORTED, M3-D5). `Content::Con(TyCon)` is 20
  bytes (`TyCon` is four symbols).
- `TypedIr` (`nuni_ir`): `expr_type`, `pat_type`, `def_scheme` (top level only), `inst`.
  `LetDef` binds a local with no `PatId`; record and `as` patterns bind locals directly.
- `TypeTable`: `TypeNode` children in `Vec`/`Box`; `intern` clones each node into its dedup
  key. `TypeBuilder` (`types.rs`) builds interface types from annotations and can produce
  `Record { ext: Some(<record>) }`; it cuts off at depth 1,000 to `Error` with no `Limit`, its
  memo ignoring depth (review-log M3 CP4+5 N2). `nuni_side::to_raw` gives
  `nuni:Internal.BadExtension` for such a record (M3 CP2 N3).
- `nuni_recheck` returns `NotImplemented`. Gate B runs only in `nuni_parity run`; `corpus
  check` refuses `through >= Types` (no typed corpus builds); a failed rewrite build marks
  every module Excluded (no per-module fallback yet).
- Elm facts used below (0.19.1 source): a kernel reference is `CTrue`
  (`Type/Constrain/Expression.hs:49`); `.elmi` keeps only exposed values
  (`Elm/Interface.hs`); ports and an effect module's generated `command`/`subscription` are in
  the saved environment (`Type/Constrain/Module.hs` `letPort`, `letCmd`, `letSub`), and
  `constrainEffects`/`checkMap` check `init`, `onEffects`, `onSelfMsg`, `cmdMap`, `subMap`.

## Design
### Inference (`nuni_sema::infer`)
Accepts and rejects what `Type/Constrain/*.hs` and `Type/Solve.hs` do, with direct
level-based solving (D6):
- **Expressions:** `if`, `case`, `let` (SCC groups, generalization per group at the `let`'s
  level, annotated `let`s as at top level), tuples, lists, records (literal, access, update,
  accessor), negation, operators through their function's scheme, union and record-alias
  constructors, kernel references (a fresh variable per use).
- **Patterns:** every form, with `let` and `case` destructuring.
- **Records** are rows. Shared fields are unified in field-name (string) order, as Elm's
  `Map` order, so the reported field and any poisoning never depend on symbol numbering (I12);
  a failed record unification reports every mismatched field sorted by name.
- **Ports** take their annotations. **Effect modules:** `command : MyCmd msg -> Cmd msg` and
  `subscription : MySub msg -> Sub msg` are generated, and `init`, `onEffects`, `onSelfMsg`,
  `cmdMap`, `subMap` are checked against `constrainEffects`'s shapes (Types errors).
- **Imports** instantiate from the interface's `TypeTable` through a memo keyed by (import,
  `TypeId`) (an offset per imported table into one stamped scratch per worker thread). Parts
  that reach no quantified variable are converted once per module and shared; only parts that
  reach a quantifier are copied per use. The work budget adds the distinct imported
  `TypeId`s reached, counted once per module (the architecture's I5 formula), and row-merge
  steps; `Limit` never fires on corpus code.
- **Errors:** Types `Error` diagnostics, one stable code per Elm error kind (mismatch,
  infinite type, rigid escape, bad class, effect shape, …), our own wording.
- `TypeBuilder` gets the I5 type-term limit with a `Limit` diagnostic, and its alias memo
  never reuses a cut-off result at another depth.
- Deleting `Def::unsupported` also deletes `codes::UNSUPPORTED`, canon's `unsupported_at` and
  `ann_in_subset`, the driver's `limits.rs` test of it, and the CLI help's subset sentence.

### Types (`nuni_ir`) — amends the architecture's Types and Typed IR sections
- **Canonical records:** every `TypeTable` record is flat; its `ext` is a `Var` or absent,
  never a record or alias (fields gathered through the extension chain and aliases, as Elm's
  `variableToCanType`). `freeze` and `TypeBuilder` both produce it; a debug assertion and
  recheck enforce it; `to_raw` relies on it.
- **Equality modulo aliases** is O(1): a side array `unaliased[TypeId]`, filled in one forward
  pass (children precede parents in every table).
- **Reads go through a view:** `TypeTable::view(id) -> TypeView<'_>` with slices; no consumer
  names the storage, so it can change inside `nuni_ir` alone.
- **Typed IR additions:** `local_type: IndexVec<LocalId, TypeId>` (every binder, including
  `let` definitions and record and `as` patterns); `let_scheme` per `LetDefId`; quantifiers of
  every scheme as `(start, len)` into one pool, in the order `inst` rows follow. `inst` rows
  exist for every polymorphic global (values in scheme order, union constructors in parameter
  order, record-alias constructors in alias-parameter order, ports in annotation order) and
  every generalized `let` local, never for kernel references. A field access's or update's
  record type is `expr_type` of its record child (flattened), not stored again.

### Recheck (`nuni_recheck`, I7) — `recheck(&TypedIr, &DepInterfaces) -> Result<(), Vec<RecheckError>>`
Independent of `nuni_sema`. `DepInterfaces` includes the module's own interface
(constructors, ports, effect functions). Rules, per node, from recorded types only:
- calls, lambdas, `if`, `case`, records, lists, tuples, patterns: the local typing rule;
- a `Local` use equals its binder's `local_type`, instantiated through its `inst` row when the
  binder is generalized; a global use equals its scheme instantiated with its `inst` row
  (substituted into the module's table; `inst` length equals the quantifier count);
- every definition's body type equals its scheme's type up to the skolem renaming, which
  `freeze` records; a scheme's quantifiers are exactly its generic variables, none free in a
  binder's type in scope at the definition (catches over- and under-generalization);
- records canonical; walks carry visit marks or a pair memo and the type-depth bound.
A recheck failure in the gate is a mismatch line (exit 1), not only a unit-test failure.

### Harness (`nuni_parity`)
- **Typed corpus builds:** `corpus build` adds a `rewrite-exposing` build per member;
  D12's per-module rewrite fallback replaces "every module Excluded"; `corpus check` runs
  through Types.
- **Stripped corpus:** two variants, `stripped-annotations` (verdicts; nuni checks exactly
  these bytes, edited in memory) and `stripped-rewrite` (types), both in the cache key (amends
  the architecture's variant list). Elm rejecting a stripped module is a verdict to match.
- **Gate B** compares every `Interface.values` entry (ports and effect functions too), read
  from `result.interfaces`, on modules both sides accept.
- **Negative suite, types stratum:** operators that break types, not names (swap arguments,
  change a literal's kind, drop a record field, wrap in a list, drop a constructor argument),
  with the 15% rule at Types.
- **Ledger seeding** (architecture M4): `elm-0.19.2-zero-based-regions`, 0.19.1 bugs fixed in
  later releases and in Zokka's `FIXED_BUGS.md` that the corpus or tests reach, each with a test.

### CLI
`dump types --expressions`: one line per expression, ordered by start then end descending
(outer first), `LINE:COL-LINE:COL TYPE`, variables named per line; `--json` gives `start`,
`end`, `type`. The default stays one line per definition.

## Data layout
- **Union-find** (delegated decision): `parent`, `level` and fixed-size `content` arrays;
  `TyCon`s interned per module to a `u32`; type-application arguments, record fields and an
  alias's arguments and `actual` in one side pool as `(start, len)`; a "ground" bit (no
  variables below) lets `occurs`, `generalize` and `instantiate` skip ground subterms; walk
  marks are generation stamps. No allocation per variable or per use: quantifiers are
  recorded once at generalization as a pool range, `inst` rows appended to one array.
- **`TypeTable` storage:** behind the view (above). Default: 16-byte nodes, children in one
  `extra: Vec<u32>`, `TyCon`s once per table, dedup by hash with a collision chain comparing
  in place (no cloned key, std only). Spike in CP1 (M4-D5) decides whether this lands in M4.

## Invariants & verification
- **I5, I6:** extended to every form; adversarial workloads end `Accept` with no `Limit`.
- **I7:** recheck in the gate on every accepted module, and in `analyze_no_panic` (raised to
  Types) on every accepted input; a mutation test corrupts one recorded type per node kind
  and per scheme (drop a quantifier, add an environment variable) and requires failure.
- **I9 for types:** 2,000 local mutants; definitions outside the mutated one and its
  dependents keep their types; a planted Types error in an unrelated definition; at least
  15% of mutants must reach Types and change a Types diagnostic or type.
- **I8, I12:** the determinism test adds the types-stratum mutants and a planted multi-field
  record mismatch, and compares types (already printed).
- **Conformance:** `tests/conformance/types/*` per spec rule, including a kernel effect module
  with a wrong `onEffects` (review-log M2 CP4 N2).

## Performance workloads
- Existing: W1–W3, S5, `mm-*`, noredink-ui.
- New: exponential let-polymorphism 20 levels; unify an imported 5,000-field alias 1,000
  times (architecture); `mm-types`, 200 modules each using 50 values of one module with
  large record types.
- Budgets: inference near-linear in HIR nodes; instantiation linear in distinct `TypeId`s
  reached, once per module; no per-variable or per-use allocation. Full-check ratio logged.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M4-D1 | Union-find arrays, interned `TyCon`s, one side pool, ground bit | `Vec` per variable | no per-variable allocation; cheap instantiation of closed types | OPEN |
| M4-D2 | Error kinds mirror Elm's, own wording | Elm's messages | wording is not gated | OPEN |
| M4-D3 | Stripping removes `let` annotations too | top level only | principal types everywhere | OPEN |
| M4-D4 | Dependencies checked through Types | trust Elm's build | a nuni bug in a dependency is visible | OPEN |
| M4-D5 | `TypeTable` read through a view; flat storage | `Vec`/`Box` nodes | consumers stay valid when storage changes; rule: CP1 swaps storage behind the view for interface types and measures W3, noredink-ui, `mm-*`; flat storage lands in M4 if it wins beyond 2x noise, else in the full pass | OPEN |
| M4-D6 | Shared record fields unified in name order | symbol order | I12 | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| Elm's solve order picks a different first error. | Positions are a metric. If the first-error mismatch rate exceeds 20% of rejected modules, align `let` and `case` constraint order with `Constrain/Expression.hs`. |
| Whole-project `exposing (..)` rewrites fail on many members. | CP6 starts by counting rewrite failures that the pristine build does not have (spike); the per-module fallback handles them; any left are ledgered, never silently Excluded. |
| Alias residue in `.elmi` against nuni's `Alias` nodes. | `normtype` expands on both sides; any residue is a normalization rule with a test. |
| Type-checking dependencies costs every check. | Measured in the gate; if the 10x target loses its 2x headroom, the architecture's rule applies (interface instantiation, inference allocation, then scheduling). |

## Checkpoints
1. **Contract and recheck skeleton.** The `nuni_ir` additions, the view API, canonical
   records, `unaliased`; recheck for the M1 subset (calls, lambdas, locals, schemes); the
   M4-D5 spike. Accept: recheck passes on M1-subset corpus modules and fails on every
   corrupted node and scheme kind.
2. **Expressions.** As in Design. Accept: conformance tests per form; I6 per form; recheck
   covers them.
3. **Patterns and `let`.** Every pattern, `let` generalization, `let_scheme`, `local_type`.
   Accept: as CP2, plus the over/under-generalization mutants fail recheck.
4. **Records.** Rows, access, update, accessors, extensible annotations, record-alias
   constructors, name-order field unification. Accept: as CP2; a local 5,000-field alias
   unified 1,000 times is linear with no `Limit`.
5. **Imports, ports, effects, the whole language.** Instantiation with the per-import memo
   and ground sharing; ports; effect modules; `Def::unsupported` deleted; dependencies
   through Types; `analyze_no_panic` through Types. Accept: elm/core, json, html, browser,
   virtual-dom type-check; the imported 5,000-field workload and `mm-types` end `Accept` with
   no `Limit` and are linear; Gate A through Types on the corpus.
6. **Typed oracle builds and Gate B.** `rewrite-exposing` corpus builds with the per-module
   fallback; the two stripped variants; Gate B on corpus and stripped corpus; the ledger
   seeded. Accept: Gate A and Gate B 100% on both, exceptions only ledgered; rewrite failures
   0 or ledgered.
7. **Negative suite, I9, determinism.** Accept: 0 mismatches; both 15% rules hold; a planted
   cascade fails I9; the planted record mismatch is identical under every seed.
8. **Dump, spec, speed.** `dump types --expressions`; `docs/spec/06-types.md` with the
   inference rules; workloads; the full-check ratio. Accept: spec coverage 0 problems;
   budgets met; ratio logged.

## Amendments

## Review history
- Draft (2026-11-24), written during milestone 3's long fuzz runs.
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES, DATA-LAYOUT): 18 blockers raised, 9 distinct,
  all fixed; 1 cut applied (Content size: intent plus interned `TyCon`s), 0 rejected, 2 spikes
  folded into decision rules (M4-D5 storage, CP6 rewrite failures). Main changes: `local_type`,
  `let_scheme` and the scheme rules in recheck; canonical flat records and O(1) equality modulo
  aliases; `TypeTable` behind a view; the per-import instantiation memo with ground sharing and
  the I5 budget; typed corpus builds and two stripped variants (D12); ports and effect modules
  typed and in Gate B; name-order field unification (I12); ledger seeding.
