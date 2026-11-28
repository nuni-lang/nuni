# Milestone 3 — Modules, imports, names, parallel driver

## Goal
Projects load with their dependencies and canonicalize in parallel. Every module's verdict
through the Names phase matches elm 0.19.1 on the corpus and the negative suite, and name
resolution and operator structure match the oracle's `.elmo` output (Check R).

## Scope
- **Builds:** dependency loading (`nuni_elm_project`); the driver's phase 2 (symbol merge,
  import resolution, cycles) and parallel phase 3; full canonicalization of the 0.19.1
  language except GLSL (`nuni_sema`); full `Interface`s with every type except value schemes
  beyond the M1 subset (`nuni_ir`); the `.elmo` decoder and Check R (`nuni_parity`); a names
  stratum in the negative suite; spec chapters 4 (modules and imports) and 5 (names and scope).
- **Not in M3:** inference beyond the M1 subset (M4); exhaustiveness and `main` (M5); the
  0.19.2/0.19.3 binaries; speed gating (tracked only).

## Current state
- `nuni_elm_project` reads one `elm.json` and its source directories, loading no dependency.
- `nuni_driver::check` parses serially and analyzes modules one by one with no imports.
- `nuni_sema::canon` lowers the M1 subset and gives Names `UNSUPPORTED` (3009) for the rest
  (M2-D6); it reads names with `NameSyms::get`, a binary search per token.
- `nuni_ir`: `ExprKind` covers literals, locals, globals, lambdas and calls; `Interface` has
  `values`, `by_name`, `types`; `TypeNode` has `Var`, `Con`, `Fn`, `Unit`, `Error`.
- `nuni_parity`: the oracle cache stores every `.elmo`; `elmbin` decodes `.elmi`; records have
  `resolved` and the conformance parser reads `expect-resolved`, both unused. Corpus dependency
  sources are in `$NUNI_CACHE/corpus/src/<author>/<pkg>/<ver>/`.

## Design

### Projects and dependencies (`nuni_elm_project`)
- `load_with(dir, &Packages { root, solution })`: `root` is a directory laid out
  `author/pkg/version/{elm.json,src}`; `solution` is the exact versions (`None`: an application
  uses its `elm.json`; a package takes, for each dependency, the newest version under `root`
  that satisfies every constraint on it, or fails). Missing packages are a load error naming
  them. Callers: the CLI passes `$ELM_HOME/0.19.1/packages`; `corpus check` and `negative
  check` pass `$NUNI_CACHE/corpus/src` and the member's solution; `run` and conformance pass the
  oracle home's `packages`.
- Each dependency becomes a `Package` with `exposed-modules`, `direct_deps`, kernel modules
  (`src/Elm/Kernel/*.js`) and every module under `src/`. `dump types` loads the newest
  elm/core under `$ELM_HOME` (a load error if absent; its CLI tests use a scratch home), so
  default imports resolve; `dump tokens` and `dump cst` need nothing.

### Driver (`nuni_driver`) — amends the architecture's `Options` and `ProjectResult`
- **Options** gain `through: Phase` (default `Main`): analysis stops after that phase and
  verdicts use diagnostics up to it (M3-D1). Until M4, modules outside the root package are
  analyzed through `min(through, Names)`, so a dependency never fails on inference that
  does not exist yet; their value schemes are the poison type. `threads = 0` is clamped to 1.
- **ProjectResult** holds every analyzed module, each with its package, its resolved imports
  and its `ModuleOutcome`, plus a `ModuleId → (canonical name, Arc<Interface>)` table. The CLI
  and the harness report root-package modules; any non-root module that is not `Accept` is
  reported as a dependency failure (Elm built those packages): a mismatch in `run`, `corpus
  check` and `negative check` (exit 1) and a failure for `nuni check` (exit 1).
- **Phase 1** (parallel): lex, parse, intern into file-local tables.
- **Phase 2** (serial, fallible: an interner overflow is `Limit`), as the architecture's
  Concurrency model, plus:
  - imports resolve per package scope with `default_imports` added; not found, ambiguous,
    ambiguous-local and ambiguous-foreign are Imports diagnostics on the importer
    (`Build.hs:278-309`);
  - kernel imports (`Elm.Kernel.X`) only in kernel packages, needing `X.js`;
  - a local module named like a direct dependency's exposed module is never analyzed: as a
    root its verdict is `Blocked` with no diagnostic; an importer gets an ambiguous import
    (`Build.hs:276-278`);
  - only dependency modules reachable from the root's imports are analyzed; the others' trees
    and diagnostics are dropped at the end of phase 2;
  - cycles: Tarjan over modules without syntax errors; members `ProjectError`, dependents
    `Blocked`.
- **Phase 3**: the ready queue, `catch_unwind` per module, interfaces published before
  dependents are released; dependents of an `Internal` or `Limit` module are `Blocked`.
  Results are sorted (I8).

### Canonicalization (`nuni_sema`)
Follows `Canonicalize/*.hs` (Module, Environment, Environment/{Foreign,Local,Dups}, Type,
Pattern, Expression, Effects) and reports their errors as Names diagnostics:
- **Environment.** Foreign: imports with aliases and `exposing`, qualified and unqualified
  names, ambiguity reported at the use. Local: declarations, constructors, types, aliases,
  duplicates and clashes.
- **Declarations.** Unions, aliases (arity; recursive aliases are errors), annotations as full
  canonical types (arity, unknown types), ports (`Canonicalize/Effects.hs` payload rules, on
  dealiased types), effect managers (elm/core).
- **Expressions and patterns.** Every form; operator chains by shunting-yard over the binops in
  scope (precedence and associativity conflicts are errors); `let` SCCs with cycle checks;
  constructor-pattern arity; the binding rules everywhere.
- **Exports.** `exposing` lists, `Type(..)` and operators.
- **Built-in `List`.** Elm puts `List` into every module's unqualified type scope by itself
  (`Foreign.hs:62-64`), elm/core included; `List.List` and `import List exposing (List)` are
  errors (`Environment.hs:169-184`). It is a reserved head, `elm/core:List.List`, present only
  in that scope, with conformance tests for both rejections.
- **Record-alias constructors** live in the constructor namespace as `ItemRef(Alias, i)`; their
  arguments follow the record's field declaration order (`Foreign.hs:170-180`).
- **Inference** keeps the M1 subset; a definition that uses anything else, including any other
  module's value, gets one Types-phase `UNSUPPORTED` until M4 (M2-D6 moves from Names to
  Types).

### IR (`nuni_ir`)
- `ExprKind`, `PatKind` and `AnnKind` cover the canonical language, each at most 16 bytes
  (a `const` assert on all three). A binary operator is `Call` whose function is a `Global`
  node spanning the operator token. A head plus arguments (constructor patterns, type
  applications) stores a `u32` index into a per-HIR `heads: Vec<GlobalRef>` and the arguments
  as an `extra` range (12 bytes plus the tag).
- `Hir.sccs` becomes CSR (`scc_members`, `scc_bounds`); M4 inference and recheck read it.
- `Interface` gains `canonical`, `ctors` (union, tag, argument types), `unions` (params, ctors,
  visibility), `aliases` (params, body, whether it is a record alias) and `binops`, all as
  canonical `TypeTable` types. `TypeNode`'s `Con` is renamed `App` (one encoding of
  an applied type, keeping hash-consed equality) and it gains `Record`, `Tuple` and `Alias`, as
  the architecture's Types section lists them. `by_name` holds only importable entries.

### Check R (`nuni_parity`) — amends the architecture's digest
- The `.elmo` decoder reads `Opt.LocalGraph` (`AST/Optimized.hs`), on a 64 MiB thread.
- The digest per top-level definition is `G ; O`: `G` is the sorted set of globals its own
  expression references (from the expression, not the node's dependency set, and without the
  definition itself); `O` is the sorted multiset of its operator trees: one per operator call
  (a call whose callee is an infix operator's target or `Basics.negate`) that is not itself a
  direct argument of an operator call, printed nested as `callee(arg,arg)` with `_` for any
  other argument (`a + f (b * c)` gives `add(_,_)` and `mul(_,_)`). The oracle's operator
  targets are the `func` of every binop in the dependency interfaces (`artifacts.dat`) and in
  the root package's own `.elmi` (elm/core, elm/parser and elm/url are corpus roots); nuni's are
  the binops of every analyzed interface; neither side reads the other. Kernel references are
  not globals on either side. The exact text (`G` comma-separated, `O` space-separated,
  `pkg:Mod.name` with `app` for applications) goes into the architecture at checkpoint 1.
  Sorting makes `.elmo`'s reorderings
  (record and update fields, `let` order, `case` deciders) irrelevant; nesting keeps
  precedence and associativity. Normalization rules (`TailCall`, `Cycle`/`VarCycle`, port
  coders, `VarEnum`/`VarBox`, effect managers, `True`/`False` as `Bool` literals, pattern
  constructors absent from `G`) are named, each with a test.
- Gate R compares `resolved` for every value definition nuni has in a root module both sides
  accept (`.elmo` also has nodes for constructors, record-alias constructors and ports).
- The harness passes its comparison phase as `Options.through`.

### Harness projection through Names
- nuni `Blocked` against oracle `blocked` is a match. Otherwise, for any `through` from Imports
  on, an oracle `blocked` module is *unjudged* when it has at least one blocking import and
  every blocking import (from nuni's resolved imports) was rejected in a phase after `through`
  or is itself unjudged, evaluated in topological order (a unit test covers a three-module
  chain). Unjudged modules are counted and listed, neither matches nor mismatches, and do not
  make the exit code 2.
- Records are written for root-package modules only and joined by (package, module).

### Negative suite
- A names stratum: operators that rename a reference, drop an import or an `exposing` item,
  duplicate a definition, or swap a constructor's case, judged through Names. Sanity: at
  least 15% rejected at Imports or Names.
- Mutant directories are rebuilt as staged copies when their file set changes, and carry the
  member's kernel `.js` files (review log, M2 CP8 N1 and N2).

## Data layout
- Sema reads a name in O(1): the CST helpers sema uses (`first_significant`, the name
  accessors of the views) return a significant-token position, and the tree keeps, per
  significant token, its `NameSyms` ordinal, built by one linear merge in the parser (it
  replaces the binary search; no per-token array).
- Canonicalization allocates nothing per name or per scope entry; it is linear in HIR nodes.
- New IR variants keep the 16-byte bound; spans stay parallel arrays.

## Invariants & verification
- **Gate A** through Names: `corpus check --through names` and `negative check` 100%. In the
  conformance runner, chapter 4 and 5 rules map to Names (import `exposing`, aliases and exports
  are Names checks in Elm; comparing through Names includes the Imports verdict), and an
  `expect-resolved` line raises a test to at least Names. The negative suite is judged through
  Names, its sanity rule per stratum (Syntax for the M2 operators and elm-format, Imports or
  Names for the names stratum), and its dependency-shadowing exclusion is dropped.
- **Check R** on every definition of root modules both sides accept; or, per D18, the
  operator-pair matrix.
- **I8:** `threads = 1` against `threads = 24`, identical results, on the corpus, the
  conformance tests and the names stratum, messages and labels included.
- **I9 (names):** the M2 mutation suite extended to Names diagnostics (declarations that do not
  reference the mutated one keep them).
- **I12:** the seeded interner, now also permuting the cross-file merge order, diffed with
  messages on the conformance tests, the names stratum and the corpus. Well-known IDs stay
  fixed (they are constants in code); I12 relies on string order for anything they meet.
- **Driver robustness**, under a timeout: cycles; missing, ambiguous and shadowing imports; an
  injected panic; a test hook that exhausts the I5 work budget (`Limit`, dependents
  `Blocked`); zero modules; zero schedulable modules; `threads` 0, 1 and more than modules.
  The pool drains and every module gets a verdict.
- **Kernel packages:** elm/core, json, html, browser and virtual-dom, each analyzed as a root,
  have no diagnostic through Names.
- **Fuzz:** `parse_roundtrip_wellformed` runs the driver through Names against fixed elm/core
  sources; `analyze_no_panic` (the architecture's target) analyzes against fixed elm/core
  interfaces (60 s short, 2 h long).

## Performance workloads
- Parse plus canonicalize as a share of the oracle's cold build on the gate projects, logged.
- Canonicalization is O(n) in HIR nodes with O(1) name reads; a 100,000-term operator chain
  and the S5 shapes stay linear. Gate: W1–W3, S5 and `bench parse` against recorded results.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M3-D1 | `Options.through`; non-root modules through `min(through, Names)` until M4 | always analyze everything | A dependency rejected at Types (inference is M4) would block every importer | OPEN |
| M3-D2 | Dependencies from sources, recanonicalized every run | `artifacts.dat` interfaces | LOCKED: no interface cache | OPEN |
| M3-D3 | Analyze only dependency modules reachable from the root | every exposed module, as Elm builds packages | Dependencies are oracle-accepted; bounds work. Kernel packages are checked as roots | OPEN |
| M3-D4 | Check R from `.elmo` with the sorted-tree digest; the D18 matrix if decoding is not done at close | an ordered preorder digest | `.elmo` reorders fields, `let`s and `case` branches | OPEN |
| M3-D5 | `UNSUPPORTED` moves to Types for what inference cannot type | keep it in Names | Names is complete; through Names the comparison is real | OPEN |
| M3-D6 | Interner merge stays serial unless it exceeds 5% of a cold check | parallel now | The architecture's delegated rule | OPEN |
| M3-D7 | `nuni check` defaults to `--through names` until M4, said in `--help` | `main` | Until inference exists, `main` reports every module of a real app rejected or blocked | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| `.elmo` differs from a source reading beyond the named rules | Checkpoint 1 decodes elm-spa-example, a port module and a spike module (a `case` with operators in reordered branches, two independent `let` definitions with operators, a self-recursive and a mutually recursive pair) and diffs them by hand. If the sorted digest still differs, amend it before any `expect-resolved` header is written. |
| Elm reports a names error at another site or phase than the obvious reading | Every rule is read in `Canonicalize/*.hs` and `Reporting/Error/Canonicalize.hs`, with a conformance test per error kind, judged by the oracle. |
| Recanonicalizing dependencies every run is slow | Measured at checkpoint 8 and logged; gated at M6. |
| More `elm_compat` rules than planned | Each gets a `DiagCode` and a test, recorded in the Amendments. |

## Checkpoints
1. **`.elmo` and the oracle digest:** the decoder, the oracle-side digest, the hand diffs and the
   spike, written into the Amendments; the architecture's digest amended. Tests: the decoder on
   every cached corpus `.elmo`; three hand-worked digests. Accept: every corpus `.elmo`
   decodes; the rules are listed.
2. **Dependencies and IR:** `load_with` and its three callers; the extended `Interface`,
   `TypeNode`, CSR SCCs and the per-token name ordinal. Tests: loader unit tests on a scratch
   package root; every included member loads with its dependencies. Accept: both.
3. **Driver:** phases 2 and 3, `Options.through`, `ProjectResult`, `nuni check --through`
   (default names), `dump` with elm/core, parse-only and naming the module from its CST header
   (cleanup log D1). Tests: the robustness test; I8 on fixtures; conformance for missing,
   ambiguous-local and shadowing imports (root and importer) and cycles (directory tests), and
   a driver unit test for ambiguous-foreign (the shared oracle home has no clashing packages). Accept: the robustness test
   passes; the Imports tests match the oracle.
4. **Environment and exports.** Tests: conformance per error kind (unknown import exposing,
   ambiguous name, duplicate declaration, exposing a missing name). Accept: they match.
5. **Declarations and types.** Tests: conformance per error kind (arity, unknown type,
   recursive alias, bad port). Accept: they match; elm/core has no diagnostic through Names.
6. **Expressions, patterns and Check R:** every form, operators, `let` SCCs; nuni's digest; Gate
   R and the unjudged category in `run` and `corpus check`. Tests: conformance per error kind
   (unbound, shadowing, operator conflicts, cyclic values, pattern arity); `expect-resolved` on
   operator tests. Accept: Check R on the conformance tests; the five kernel packages have no
   diagnostic through Names.
7. **Corpus, negative suite, ledger and spec:** `corpus check --through names` with Check R;
   mutant directories rebuilt with kernel `.js`; the names stratum; `parity/ledger.toml` with
   its first entry (I5's depth limit) and ledgered conformance tests checked against the header
   (M1 CP6 N3); `Tally` counts internal errors on their own (M2 CP6 N4); chapters 4 and 5.
   Accept: Gate A 100% through Names on the corpus and the negative suite; Check R passes (or
   the D18 matrix); `spec-coverage` passes.
8. **Locality, determinism and speed:** I9 for names, I12 and I8 as above, the fuzz targets, the
   speed share. Accept: all hold; fuzz short budgets pass; the share is logged; W1–W3, S5 and
   `bench parse` within noise.

## Amendments
- CP1: the `.elmo` decoder (`nuni_parity::elmo`) reads all 13,805 cached corpus `.elmo` files
  (266,323 top-level definitions). The spike module (`tests/parity-fixtures/m3-elmo-spike`) and
  hand diffs of elm-spa-example (`Api.Endpoint`, `Article.Body`) and elm-conduit's
  `Port.Outgoing` settle the digest's rules, which nuni's side must mirror: a self tail call is a
  `TailCall` (no self global); a cycle's members reference each other as globals (`VarCycle` for zero-argument members,
  `VarGlobal` for functions); `True`/`False` are `Bool` literals (no global); constructors used as values are
  globals (`VarBox`, `VarEnum`, `VarGlobal`), constructors in patterns are not; `Debug` functions
  are `elm/core:Debug.*` (`VarDebug`); kernel references are not globals; ports are not
  definitions, but references to them are globals; record fields, `let` groups and `case`
  branches reorder freely (the sorted digest absorbs it). `::` is `List.cons`, `|>` `apR`, `<|`
  `apL`, `<<`/`>>` `composeL`/`composeR`, all read from elm/core's own binops. `nuni_parity
  decode` prints the digests of an `.elmo`. Review: the depth limit is 20,000 (a 60,000-deep
  chain overflowed the 64 MiB stack) with iterative digest printing and drop; the spike now
  covers every rule (constructors as values in all three forms, constructor patterns, `Debug`,
  a record-alias constructor, a port), and elm/core's `Task.perform` the effect-manager rule;
  the rules are in the architecture's Check R paragraph.

- CP2: `load_with` exists and every corpus member loads with its dependencies (1,902 members,
  19,485 packages, 143,203 modules), but its callers switch over in CP3: loading dependencies
  before the driver reports root modules only would turn every elm/core module into "no record
  from the oracle". `Member` gains its manifest solution.
- CP2: O(1) name reads use a galloping cursor in `NameSyms` (`get_near`, amortized O(1) because
  canonicalization reads names nearly in order), not significant-token positions: reaching a
  position from a token index needs its own search or a per-token array.
- CP2: `AnnKind::Con(TyCon)` stays as milestone 1's form until CP5 canonicalizes types against
  imported unions, so `AnnKind`'s bound is 20 bytes until then (16 after).
- CP2: `TypeNode::{Tuple, Record, Alias}` are boxed: a second inline `Vec` variant cost `App` its
  niche, growing every node from 40 to 48 bytes and W3 by 11% (A/B against CP1, now +3.1%, within
  noise); a `const` assert keeps 40.

- CP2 (review): `by_name` lists only exposed values (a unit test); a package without a given
  solution resolves constraints without backtracking (a later constraint that breaks an earlier
  choice is an error even when another version would satisfy both): the CLI's convenience only,
  since the harness always passes the corpus solution.

- CP3: phases 1–2 crawl as Elm's builder does (parse the root package, resolve, parse what that
  reaches, repeat) instead of parsing every dependency module and dropping the unreachable ones:
  a dependency module nothing imports is never read (corpus check: 10.5 s with dependencies).
- CP3: the dependency ceiling is `Imports` (`nuni_driver::DEPENDENCY_CEILING`), not `Names`,
  until canonicalization covers elm/core (CP5): through Names, milestone 1's canonicalization
  rejects every elm/core module and would block every root module.
- CP3 (Elm's rules, each with a test): a dependency's `Elm.Kernel.X` import always resolves
  (`Details.hs` `SKernelForeign`: elm/html imports `Elm.Kernel.VirtualDom`), the root's needs its
  `.js`; a cycle member with import errors is `ProjectError` (cycles are checked before any
  module: the architecture's verdict order is amended); a shadowed module is `Blocked` with no
  diagnostics even when its syntax is broken; an exposed module listed twice is one module.
- CP3: ambiguous-local and ambiguous-foreign are driver unit tests only: the harness gives Elm
  every module as a root, and two roots of one name are a project problem before any import.
- CP3: spec chapter 4's import rules are written now (`spec-coverage` needs every cited rule);
  CP7 completes chapters 4 and 5. Headers gain `expect: blocked | project-error`.
- CP3: default imports are added only when elm/core is a direct dependency (in-memory test
  projects have none); `nuni dump types` loads the newest elm/core from `$ELM_HOME`.
- CP3: `Options.inject` (hidden) injects panics and limits for the robustness test.
- CP3: phase 1 and 3 worker counts follow the work (a parsing worker per 256 KiB; phase 3 counts
  only modules analyzed past Imports): a worker per module made W1 7.7% slower with 24 threads.
  `nuni check` uses every core. Loading elm/core and elm/json costs 2.5 ms per check (M3-D2).
- CP3 (corpus): members depending on a GLSL package are excluded at `corpus fetch` (8 members);
  mutant directories are keyed by member (a reused mutant ID kept another member's files). The
  new mutants found a parser gap: between operands a `.` always starts an accessor in Elm, so
  `a .| b` is a syntax error (fixed, spec `grammar.expr.operator`).
- CP3: `corpus check --through imports` still has 12 "oracle blocked, nuni accept" modules (an
  import rejected after Imports): the unjudged category, CP6.

- CP3 (review): through Syntax the import graph decides nothing (no Imports diagnostics, cycles,
  import errors, shadowing or blocking), as Elm reports every module's syntax errors; a default
  import takes the span of a written import of the same module (Elm's `regionDict`). An
  interner overflow in phase 2 still panics (more than 2^32 distinct names; the plan's `Limit`
  is not built), and cycle members carry no diagnostic naming the cycle: `ProjectResult` has no
  project-error list yet (review log).

- CP4+5 as one checkpoint: every module's default imports (`Maybe exposing (Maybe(..))`, …)
  need elm/core's interfaces, which need its declarations and types canonicalized; a CP4 alone
  would need throwaway handling of unanalyzed interfaces. At its end the dependency ceiling is
  `Names` (elm/core, json, virtual-dom and browser as roots have no diagnostic through Names).
  elm/html as a root is rejected at Imports, by Elm too: it imports `Elm.Kernel.VirtualDom`
  without the `.js` (`Build.hs:302-305`; the corpus check matches it).
- CP4+5: M3-D5 is in place: a definition using what inference does not cover is marked
  (`Def::unsupported`), its body is not walked when a pattern or expression is beyond milestone
  1's (checkpoint 6 walks every form), and inference gives it one Types `UNSUPPORTED`. Operators
  in expressions are resolved already (unknown and ambiguous operators are Names errors).
- CP4+5: ports and effect-manager functions are `Hir::other_values`, values `defs.len() + k`;
  types convert to interface types through `TypeBuilder` (aliases expanded, imported ones
  copied with their parameters substituted); `AnnKind::Con` is gone (16 bytes again). The
  interface table starts with the schemes' copy (no hashing) and builds its dedup index only on
  the first `intern` (`TypeTable::from_distinct`): interning every scheme node made W3 87%
  slower.
- CP4+5: spec chapter 5's environment, declaration and export rules are written now (CP7
  completes it), with 33 conformance tests.

- CP4+5 (review): a module's own `infix` operators are not in scope in it (Elm's `findBinop`
  reads only imports; spec `names.operator`); `infix` lexes as a lower name, so the
  associativity is the next one (a test pins elm/core's fixities); alias expansions are
  memoized by (alias, arguments), linear on `( A, A )` chains; a syntax-broken module keeps
  only internal errors and limits from its analysis against no imports.

- CP6: Check R's nuni side counts a written `negate x` as an operator call, as the oracle side
  does (its targets include `Basics.negate`), and leaves a definition out of its own `G` by
  name too (`Basics.negate n = -n`). The oracle's dependency targets come from the oracle home
  (`run`, conformance; `nuni_elm_project::solve` gives the versions) or the corpus artifact
  store (any stored build of a version: a package's `infix` declarations do not depend on its
  dependencies' versions). `expect-resolved` lines are checked against the oracle and raise a
  test to Names. Unjudged modules are listed (`UNJUDGED`) and counted in the summaries.
- CP6: `corpus check --through names`: 13,931 modules match with Check R on every definition
  of every module both sides accept, 0 mismatches, 3 unjudged.

- CP7: the ledger's first entry is `nesting-limit` (kind `exclude`), shown by
  `tests/conformance/grammar/nesting-limit.elm` (`-- expect: limit`, a new header form; spec
  `limits.nesting`, from the introduction's paragraph). A test citing an entry is judged on
  nuni against its header alone and its oracle lines are dropped; `conformance` prints how
  often each entry fires, and `spec-coverage` checks each entry's test cites it.
- CP7: internal errors raised after the compared phase are their own list (`INTERNAL …`,
  "N internal errors" in the summaries, exit 1), no longer a mismatch of a matched module.
- CP7: the names stratum's operators are `rename` (append `_` to a lower name), `swap-case`,
  `drop-import`, `drop-exposing` and `duplicate-definition`, 100 mutants each; mutant
  directories carry the member's kernel `.js`; the negative suite runs Check R on mutants.
  `negative check` through Names: 0 mismatches; the syntax stratum 59.2% rejected at Syntax,
  the names stratum 80.4% at Imports or Names. Each mutant is compared as its build is judged
  (holding every outcome until the end took over 6 GiB on 2,500 mutants); building many new
  mutants at `--jobs 4` can still exceed a 6 GiB cap with Elm's own processes in it.
- CP7 (review): mutant directories are not rebuilt as staged copies: they are keyed by
  (member, mutant), so a directory's file set never changes, and the oracle's cache key hashes
  the whole tree, kernel `.js` included (closes review log M2 CP8 N1). Spec rule
  `names.effects` states the effect-manager checks. A ledger entry the oracle does not need is
  a mismatch; the ledger is found from the repository root, so a subdirectory of the tests
  runs too. elm-format's cases run Check R; `negative check` counts unjudged modules and
  ledger firings.

- CP8: I8 and I12 are one test (`tests/determinism.rs`): every corpus member, conformance test
  and names mutant (2,394 projects) under six configurations (1 and 24 threads, four interner
  seeds), diffing verdicts, diagnostics with messages and labels, types and digests. Two seeds
  missed a deliberate symbol-order bug (a permutation may keep two modules' order); four catch
  it. A seeded interner also permutes the cross-file merge order in the driver. I9 for names
  (`tests/recovery_locality_names.rs`): 2,000 local body mutants; a definition referring to
  the mutated one (in either version, transitively) may change. `analyze_no_panic` analyzes
  against elm/core's interfaces built once; `parse_roundtrip_wellformed` runs the driver
  through Names with elm/core's sources (both from the corpus cache, `$NUNI_FUZZ_ELM_CORE`).

- Guard: the import scope was built eagerly, one heap list per imported name per module
  (O(importers × interface size), quadratic on `mm-both`: 106 → 4,368 M Ir over 1x–8x; 19% of
  noredink-ui's instructions). Imports now keep the interface and their explicit entries (a
  flat sorted list); a use is resolved by binary search in `by_name`, replaying the imports in
  order (Elm's `Map.union`/`Map.insert` order rule, unit-tested against `Foreign.hs`);
  operators, a few per interface, are resolved once per module. Meets the Data layout rule.

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES, DATA-LAYOUT): 14 blockers (13 distinct), all fixed;
  M3-D7 decided; a spike folded into checkpoint 1. Interfaces carry union, constructor and
  alias types; an explicit packages root; non-root modules through Names until M4;
  `ProjectResult` with a module table and imports; unjudged modules and root-only records; the
  sorted-tree digest; a work-budget robustness hook and degenerate shapes; I8/I12 on error
  paths; O(1) name reads.
- Round 2: fixes confirmed; 4 problems introduced and fixed (a transitive unjudged rule that
  needs a blocking import, significant-token positions, a `heads` table, `Con` renamed `App`).
- Closing check (DRY-RUN): 5 blockers fixed (the root's own binops as oracle targets, chapter
  4/5 and `expect-resolved` through Names, foreign values a Types `UNSUPPORTED`, the built-in
  `List`, record-alias constructors); 2 cuts.
- blueprint final

## Check R: rules both sides follow (moved from the architecture plan, M4)
Settled at M3 checkpoint 1 from `.elmo` and `Optimize/*.hs`: a
definition is a top-level value, including a record alias's constructor; ports, union
constructors and generated effect-manager functions are not definitions, but references
to them are globals (`Task.perform` references `elm/core:Task.command`); constructors used
as values are globals (`VarGlobal`, `VarBox`, `VarEnum`), in patterns they are not;
`True` and `False` are literals; `Debug` functions are `elm/core:Debug.*` wherever used;
a self tail call adds no global; cycle members reference each other as globals.
