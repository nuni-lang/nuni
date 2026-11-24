# Milestone 3 — Modules, imports, names, parallel driver

## Goal
Projects load with their dependencies and canonicalize in parallel. Every module's verdict
through the Names phase matches elm 0.19.1 on the corpus and the negative suite, and name
resolution and operator structure match the oracle's `.elmo` output (Check R).

## Scope
- **Builds:** dependency loading from `$ELM_HOME` (`nuni_elm_project`); the driver's phase 2
  (symbol merge, import resolution, cycles) and parallel phase 3; full canonicalization of the
  0.19.1 language except GLSL (`nuni_sema`); full `Interface`s minus types (`nuni_ir`); the
  `.elmo` decoder and Check R (`nuni_parity`); a names stratum in the negative suite; spec
  chapters 4 (modules and imports) and 5 (names and scope).
- **Not in M3:** type inference beyond the M1 subset (M4); exhaustiveness and `main` (M5);
  the 0.19.2/0.19.3 binaries; speed gating (tracked only).

## Current state
- `nuni_elm_project::load_with_paths` reads one `elm.json` and its source directories; it
  records `dependencies` but loads none (`crates/nuni_elm_project/src/lib.rs`).
- `nuni_driver::check` (`crates/nuni_driver/src/lib.rs`) lexes and parses serially, merges each
  file's symbols at once, and analyzes modules one by one with no imports: `Package`
  has `direct_deps`, `exposed` and `kernel_modules`, all empty in practice.
- `nuni_sema::canon` (`crates/nuni_sema/src/canon.rs`) lowers the M1 subset through the
  `ast` views and gives Names `UNSUPPORTED` (3009) for everything else (M2-D6).
- `nuni_ir` (`crates/nuni_ir/src/lib.rs`): `ExprKind` has literals, locals, globals, lambdas
  and calls; `Interface` has `values`, `by_name` and `types`.
- The oracle cache already stores every `.elmo` (`oracle::Outcome::elmo`); `elmbin` decodes
  `.elmi` and `artifacts.dat` interfaces.
- Review-log items owned here: Elm's dependency-shadowing rule (M2 CP8), mutant directories
  and kernel `.js` (CP8 N1, N2), `dump` parse-only (M2 acceptance), a fallible phase 2 and I12
  across files (M1 CP1), ledgered conformance tests (M1 CP6), the effect-manager checks behind
  `kernel-effect-module` (M2 CP4 N2), D1 (`dump` names the module from its CST header).

## Design

### Projects and dependencies (`nuni_elm_project`)
- `load(dir)` and `load_with_paths(dir)` load the dependencies too: an application's
  `dependencies` (direct and indirect, exact versions); a package's from
  `load_with_solution(dir, &[(name, version)])` (the harness passes the corpus solution), or,
  for the CLI, the newest version under `$ELM_HOME/0.19.1/packages` that each constraint
  admits. Missing packages are a load error naming them.
- Each dependency becomes a `Package` with its `exposed-modules`, its `direct_deps` (as
  indices), its kernel modules (`src/Elm/Kernel/*.js`) and every module under `src/`.
- `nuni_elm_project` stays out of the frontend crates (crate graph).

### Driver (`nuni_driver`)
- **Options** gain `through: Phase` (default `Main`): analysis stops after that phase, and
  verdicts use only diagnostics up to it (M3-D1). The harness passes its comparison phase; the
  CLI takes `--through`.
- **Phase 1** (parallel over `threads`): lex, parse, intern into file-local tables.
- **Phase 2** (serial), as the architecture's Concurrency model, plus:
  - imports resolve per package scope (own modules, then direct dependencies' exposed
    modules), with `default_imports` added; not found, ambiguous, ambiguous-local and
    ambiguous-foreign are Imports diagnostics on the importer (`Build.hs:278-309`);
  - kernel imports (`Elm.Kernel.X`) only in kernel packages, needing `X.js`;
  - a local module named like a direct dependency's exposed module is never analyzed; as a
    root it gets no diagnostic, and an importer gets an ambiguous import (`Build.hs:257-260`);
  - only dependency modules reachable from the root's imports are analyzed;
  - cycles: Tarjan over modules without syntax errors; members `ProjectError`, dependents
    `Blocked`.
- **Phase 3**: the ready queue (one mutex and condvar), `catch_unwind` per module, interfaces
  published before dependents are released; an `Internal` or `Limit` module's dependents are
  `Blocked`. Results are sorted before they are returned (I8).
- Phase 2 becomes fallible: an interner overflow gives `Limit`, never an abort.

### Canonicalization (`nuni_sema`)
Follows `Canonicalize/*.hs` (Module, Environment, Environment/{Foreign,Local,Dups}, Type,
Pattern, Expression, Effects) and reports their errors as Names diagnostics:
- **Environment.** Foreign: imports with aliases and `exposing`, qualified and unqualified
  names, ambiguity (reported at the use, as Elm does). Local: declarations, constructors,
  types and aliases, with duplicates and clashes.
- **Declarations.** Unions, aliases (arity; recursive aliases are an error), annotations as
  full canonical types (arity and unknown-type errors), ports (payload rules,
  `Canonicalize/Effects.hs`), effect managers (elm/core).
- **Expressions and patterns.** Every form; operator chains resolved by shunting-yard over
  the binops in scope (precedence and associativity conflicts are errors); `let` definitions
  in SCCs with cycle checks; the binding rules M1 already checks, now everywhere.
- **Exports.** `exposing` lists, including `Type(..)` and operators.
- **Inference** keeps the M1 subset: HIR it cannot type gets one Types-phase `UNSUPPORTED`
  diagnostic per definition (M2-D6 moves from Names to Types).

### IR (`nuni_ir`)
- `ExprKind`, `PatKind` and `AnnKind` grow to the canonical language (records, tuples, lists,
  `if`, `case`, `let`, accessors, updates, constructors, kernel references, binary operators
  as calls carrying the operator's target), each at most 16 bytes, children in `extra`.
- `Interface` gains `ctors`, `unions`, `aliases` and `binops`, as the architecture specifies;
  schemes beyond the M1 subset are the poison type until M4.

### Check R (`nuni_parity`)
- The `.elmo` decoder reads `Opt.LocalGraph` (`AST/Optimized.hs`): nodes and their
  `Set Global` dependencies, and expressions.
- The resolution digest per top-level definition is the architecture's `G ; O`. The oracle
  side comes from the `.elmo` of the pristine build; nuni's from the HIR. Records gain
  `resolved`; Gate R compares it for every definition of a module both sides accept.
- Known systematic differences (generated port coders, `VarEnum`/`VarBox`, effect managers)
  become named normalization rules, each with a test.

### Negative suite
A names stratum joins `parity/negative.toml`: mutation operators that rename a reference,
drop an import or an `exposing` item, duplicate a definition, or swap a constructor's case,
judged through Names. Sanity: at least 15% of them rejected at Imports or Names.

## Data layout
- `Interface.by_name` stays a sorted `Vec<(Symbol, ItemRef)>`, binary-searched; per-module
  scope tables in canonicalization are `FxHashMap<Symbol, …>` built once per module.
- New `ExprKind` variants keep the 16-byte bound and `extra` ranges; spans stay parallel arrays.
- The phase-3 queue holds module indices; interfaces are `Arc<Interface>` in a slot vector.

## Invariants & verification
- **Gate A** through Names: `corpus check --through names` and `negative check` 100%; the
  conformance runner compares tests through their chapters' phases (chapters 4 and 5 map to
  Imports and Names).
- **Check R** on every definition of the modules both sides accept; or, per D18, the
  operator-pair matrix.
- **I8:** `threads = 1` against `threads = 12` on the corpus: identical results.
- **I9 (names):** the M2 mutation suite extended to Names diagnostics: a mutation inside one
  declaration leaves the Names diagnostics of declarations that do not reference it unchanged.
- **I12:** the seeded interner, also permuting the merge order across files and offsetting the
  well-known IDs (M1 CP1 review note), diffed on the corpus.
- **Driver robustness:** cycles, missing and ambiguous imports, an injected panic and a module
  that never finishes inference (a test hook), under a timeout: the pool drains, every module
  gets a verdict.
- **Kernel packages:** elm/core, json, html, browser and virtual-dom canonicalize with no
  diagnostic.
- Fuzz: `parse_roundtrip_wellformed` runs the driver through Names; a new
  `canonicalize_no_panic` target analyzes against fixed elm/core interfaces (short 60 s, long
  2 h).

## Performance workloads
- Parse plus canonicalize as a share of the oracle's cold build on the gate projects
  (noredink-ui, elm-pages, the apps), logged, not gated.
- Canonicalization is O(n) in HIR nodes plus O(log n) per name lookup; a 100,000-term operator
  chain and the S5 shapes stay linear.
- Gate: W1–W3, S5 and `bench parse` against their recorded results.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M3-D1 | `Options.through`: the driver stops after a phase | a nuni-only "unsupported" verdict; checking everything | Without it, a dependency rejected at Types (inference is M4) blocks every importer; Elm's phases short-circuit too. Amends the architecture's `Options` | OPEN |
| M3-D2 | Dependencies from `$ELM_HOME` sources, recanonicalized every run | read `artifacts.dat` interfaces | LOCKED: no interface cache, dependency time counts | OPEN |
| M3-D3 | Analyze only dependency modules reachable from the root | every module of every dependency | Elm builds only what is needed; bounds work | OPEN |
| M3-D4 | Check R from `.elmo` first, the D18 matrix if decoding is not done at close | the matrix only | The architecture's D18 rule | OPEN |
| M3-D5 | M2-D6's `UNSUPPORTED` moves to Types for what inference cannot type | keep it in Names | Names is now complete; through Names the comparison is real | OPEN |
| M3-D6 | Interner merge stays serial unless the profile shows it above 5% of a cold check | parallel merge now | The architecture's delegated rule | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| `.elmo` expressions differ systematically from a source reading | Checkpoint 1 decodes elm-spa-example and a port module and diffs them by hand first; each difference is a named rule. If decoding is not done when checkpoint 6 starts, build the D18 matrix instead. |
| Elm reports some names errors at a different site or in a different phase than the obvious reading | Read each rule in `Canonicalize/*.hs` and `Reporting/Error/Canonicalize.hs`; conformance tests for every error kind, judged by the oracle. |
| Recanonicalizing elm/core and friends every run costs more than the speed budget allows | Measured at checkpoint 8 and logged; the budget is gated at M6. |
| Kernel and effect-manager code needs more `elm_compat` than planned | Each rule gets a `DiagCode` and a test; the list is recorded in the Amendments. |
| A local module shadowing a dependency's | Mirrored in phase 2 with conformance tests for the root and the importer; the negative suite's exclusion is removed. |

## Checkpoints
1. **`.elmo` and the oracle digest:** the `Opt.LocalGraph` decoder, the oracle-side resolution
   digest, and the hand diff of elm-spa-example and one port module, written into the
   Amendments. Tests: the decoder on every cached `.elmo` of the corpus without error; digests
   of three hand-worked definitions. Accept: the decoder reads every corpus `.elmo`; the
   normalization rules are listed.
2. **Dependencies:** loading from `$ELM_HOME` and the corpus solution; `Project` with direct
   dependencies, exposed and kernel modules; `corpus check` loads them. Tests: loader unit
   tests on a scratch `ELM_HOME`; the corpus loads (every member, with dependencies). Accept:
   every included member loads.
3. **Driver:** phases 2 and 3 as designed, `Options.through`, `nuni check --through`, `dump`
   parse-only and naming the module from its CST header. Tests: the robustness test; I8 on
   fixtures; conformance tests for missing, ambiguous and shadowing imports and for cycles.
   Accept: the robustness test passes; Imports conformance tests match the oracle.
4. **Environment and exports:** the full `Interface` minus types, foreign and local
   environments, exports. Tests: conformance per error kind (unknown import exposing, ambiguous
   name, duplicate declaration, exposing a missing name). Accept: those tests match the oracle.
5. **Declarations and types:** unions, aliases, annotations, ports, effect managers. Tests:
   conformance per error kind (arity, unknown type, recursive alias, bad port). Accept: they
   match; elm/core canonicalizes with no diagnostic.
6. **Expressions, patterns and Check R:** every form, operators, `let` SCCs; nuni's digest;
   Gate R in `run` and `corpus check`. Tests: conformance per error kind (unbound, shadowing,
   operator conflicts, cyclic values); `expect-resolved` headers on operator tests. Accept:
   Check R on the conformance tests; the five kernel packages canonicalize.
7. **Corpus, negative suite and spec:** `corpus check --through names` with Check R; the names
   stratum; chapters 4 and 5. Accept: Gate A 100% through Names on the corpus and the negative
   suite; Check R passes (or the D18 matrix is in place); `spec-coverage` passes.
8. **Locality, determinism and speed:** I9 for names, I12 across files, I8 on the corpus, the
   `canonicalize_no_panic` fuzz target, the speed share. Accept: all hold; fuzz short budgets
   pass; the share is logged; W1–W3, S5 and `bench parse` within noise.

## Amendments

## Review history
