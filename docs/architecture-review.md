# Architecture review

- **Date:** 2026-11-29. **Commit:** `19e9f5e` (tag `milestone-6`).
- **Scope:** the whole codebase, as the first step of the elegance phase (`docs/after-parity.md`): the
  foundations for everything `docs/` plans after parity. `nuni_parity` and `nuni_elm_project` are
  judged only as scaffolding to be deleted (after formatter parity).
- **Verdict:** NEEDS WORK (F1, F2, F3, F5 fix now; F4, F6 fix before named triggers; F7 local fixes)

## Requirements
Stated unless marked *inferred*.
- **What it is.** The frontend of nuni, an Elm-syntax language: a lossless recovering CST, canonical
  HIR, inference, exhaustiveness and a typed IR (`docs/architecture.md`, Problem & goals). Parity
  with elm 0.19.1 is done (owner, 2026-11-29; Gate A 100% on the corpus, the stripped corpus, the
  negative suite and conformance). Elm compatibility ends after parity (architecture, Non-goals).
- **Where it goes**, in order (`docs/after-parity.md`): the elegance phase (any structural change is
  allowed; speed may drop), then performance passes; formatter parity against elm-format 0.8.x
  (needs the lossless CST and a comment-preserving printer); then divergence: the language evolves
  (`docs/language-ideas.md`: effects as `Task`, abilities, encoding, in-place updates, `Simd`, SQL),
  a language server inside `nuni` (`nuni lsp`: hover, definitions, rename, completion, semantic
  highlighting), tree-sitter and TextMate grammars with our parser as their oracle, compiler-made
  structured docs (`nuni doc`), a test runner shaped like elm-explorations/test, benchmarks, a
  native backend (no interpreter), nuni's own project format and packages, and a cargo-style CLI
  (`docs/after-parity.md`, "The `nuni` toolchain CLI": no aliases, `--message-format json`, `fix`
  for migrations).
- **The structural backlog** (`docs/after-parity.md`): inference's scratch state as one vocabulary
  type; `rng` out of `nuni_base`; diagnostics as data rendered in one place; `nuni_elm_project`
  replaced by nuni's own project format; each phase module opens with its algorithm and citations;
  `nuni_recheck` presented as a small trusted checker (de Bruijn); a checkable "done".
- **Fixed from outside:** none. No public API has users beyond this repository, no persisted data
  in the field (the oracle cache and corpus are the harness's). License MIT OR Apache-2.0; Linux and
  macOS, x86-64 and ARM64; pinned nightly with Polonius (D15, LOCKED); std-only frontend (D10, OPEN).
- **Scale:** today the gate projects are 128k–160k lines with dependencies, checked in 34–49 ms;
  *inferred* target: editor-interactive (LSP) per-module rechecks, so phase boundaries must allow
  incremental checking (the brief: "checking a module is a pure function of its source and its
  dependencies' interfaces").
- **Owner's direction for this review:** the best foundations possible, "no line unvisited",
  folder structure, crate splits, module layout and style included; no structural change is off
  the table (owner, 2026-11-28 and 2026-11-29). The owner pre-authorized acting on the findings.

## As built
Line counts are source lines (tests apart); the graph is from `cargo metadata`.
- **Crates and edges.** `nuni_base` (1,468; none) ← `nuni_syntax` (5,857 incl. 1,800 generated
  Unicode tables), `nuni_ir` (1,739) ← `nuni_canon` (3,001; syntax, ir), `nuni_types` (5,768; ir),
  `nuni_recheck` (1,460; ir) ← `nuni_driver` (1,761; syntax, ir, canon, types) ← `nuni` (569; driver,
  ir, syntax, `nuni_elm_project`). Harness: `nuni_elm_project` (923), `nuni_suite` (3,590; driver,
  ir, syntax), `nuni_parity` (12,052). Enforced by `crates/nuni_parity/tests/crate_graph.rs`.
- **Syntax** (`nuni_syntax`): SoA `Tokens` with a significant-token view; one generic
  `Lexer<S: Scan>` over a SIMD and a scalar `Scan` (I4); a postorder CST of 16-byte `Node`s owning
  token ranges; a recursive-descent `Parser` split by category (`parse/{mod,module,expr,patterns,
  types}.rs`); typed views from a `views!` macro, of which about 8 of 58 have accessors
  (`ast.rs`); `print` only concatenates tokens. Two child walkers (`cst.rs:262`, `ast.rs:26`).
- **Vocabulary** (`nuni_base`, `nuni_ir`): `newtype_index!`/`IndexVec`, `Span`, the two-phase
  deterministic interner (`interner.rs`), `Diagnostic` with codes checked against the spec
  appendix, `LineIndex` (Elm and UTF-16 columns), `FxHasher`, `on_big_stack`, `rng` (used by the
  driver's I12 test mode and the interner's seeded shuffle). `nuni_ir/src/lib.rs` (1,377) holds
  IDs, SoA HIR (16-byte node asserts, spans as raw `(u32, u32)`, `Range` into `extra`), the
  hash-consed `TypeTable`, `TypedIr`, `Interface`, `display_type`; `builder.rs` (type construction
  with alias expansion), `elm_compat.rs` (port payloads).
- **Canonicalization** (`nuni_canon`): one `Lower` struct; imports replayed in Elm's order
  (`env.rs`); declarations, ports, effect managers, infix declarations (`decls.rs`); expressions,
  patterns, let cycles, operator grouping (`expr.rs`); a Tarjan (`lib.rs:660`). Reads the CST partly
  through views, partly through raw tokens and kinds. Messages: 34 `format!` plus literals.
- **Types** (`nuni_types`): `check(hir, canon_diags, &TypesInput)` runs inference, patterns and the
  `main` checks; inference is one `Infer` (about 70 fields, `infer/mod.rs`) over union-find arrays
  of bare `u32` variables, the walk and the solver split by file (`infer/{store,unify,row,
  generalize,freeze,import,annotation,group,expr,pattern}.rs`) but not by type; exhaustiveness is
  a Maranget matrix over an arena (`patterns/`); `elm_compat.rs` the `main` rules. Messages: 9
  `format!` plus literals; `show_pair` in `freeze.rs`.
- **Recheck** (`nuni_recheck`): one 1,460-line file re-deriving every typing judgment from
  `TypedIr` and the interfaces (I7); shares only `nuni_ir`; memo caches keyed by table address.
- **Driver** (`nuni_driver`): `check(&Project, &Options) -> ProjectResult`, pure; phase 1 a
  pipelined crawl (`crawl.rs`), phase 2 serial (interner merge, cycles with a second Tarjan in
  `imports.rs`, slots), phase 3 a ready-queue pool (`schedule.rs`); `Parsed`/`Read`/`Slot` repeat
  fields; Elm's package model inside (kernel authors, `elm/core` default imports, `Build.hs`
  shadowing); test hooks `Inject` and `interner_seed` in `Options`.
- **CLI** (`nuni`): one 627-line `main.rs`, hand-parsed `dump`/`check`; rendering of diagnostics
  and the per-module listing policy live here; reads Elm projects through `nuni_elm_project`.
- **Suite and harness:** `nuni_suite` (headers, runner, normtype, mutation operators, bank
  generators, its own loader and JSON reader) is oracle-free. The oracle-free checks the suite must
  keep after the harness (stripping for the instance check, I9 locality, recheck, I8/I12
  determinism, spec coverage) live in `nuni_parity` or run only on the corpus. Fuzz targets use
  `nuni_elm_project`, not the suite's prelude.
- **Data formats.** Persisted: the suite's test headers (`nuni_suite::header`), the bank, the spec's
  diagnostic codes; the harness's records, ledger, manifests (deleted with it).
- **Runtime.** No `Err` from `check`: every problem is a diagnostic or a verdict; panics become
  `Internal` per job, and a panic outside a job crashes the process (M6). Untrusted input enters at
  `SourceText::new` and the loader.
- **Verification.** Full suite green at this commit: 61 test binaries with the oracle required
  (531 s in release, with builds); conformance 326; negative suite, corpus 13,927 and stripped 10,918 with 0
  mismatches; four fuzz targets; 18 re-plants; `perf/scaling.sh`.
- **History** (last 400 commits): churn concentrates in the harness (`run.rs` 45, `main.rs` 40,
  `corpus/mod.rs` 40), the old `infer.rs` (42), `nuni_ir/src/lib.rs` (33) and the CLI (34).
  Bug-fix commits by crate: harness 9, CLI 9, syntax 5, driver 5, types 3, base 3.
- **Drift from `docs/architecture.md`:** the syntax interfaces (`lex`, `parse`, `print`
  signatures, view accessors "in source order") differ from the code; `nuni_ir` holds algorithms
  (`builder.rs`, `display_type_within`, `alias_classes`) and an Elm rule; the inference modules are
  not separate constraint generation, solving and unification (D6 forbids a constraint tree);
  `nuni_types` dev-depends on `nuni_syntax` for tests.

## Findings
Ranked by what each costs if left. Lenses that reached a finding independently are named.

### F1. Nothing compares nuni with itself (VERIFICATION) — fix now, first
- **Wrong:** every gate compares only what Elm can see: verdicts, phases, top-level types,
  resolution digests, the first error's region. The set of diagnostics, alias-preserving types
  and types below top level are pinned by nothing; `observe()` (`nuni_parity/tests/
  determinism.rs`) diffs configurations inside one build, never against a commit.
- **Evidence:** `bb05a2d` moved where a spent budget's `Limit` lands with every gate green (caught
  by review, pinned in `c5a0a82`); M5 CP6 B1 (one type printed twice) and acceptance R2 (one
  problem reported twice) were invisible to the gates; 43 of 68 codes are named by no test.
- **Cost:** the elegance phase rewrites every pass, and the diagnostics item rewrites every
  message: without a self-oracle, a behaviour change is caught only by reading.
- **Target:** a characterization snapshot of everything nuni outputs (`observe()` moved to
  `nuni_suite`, extended with every diagnostic, alias-preserving and per-expression types), taken
  at `milestone-6` over the corpus, stripped corpus, negative suite, conformance and bank, cached
  under `$NUNI_CACHE`, diffed after every change; an intended change re-records it in the same
  commit with the diff summarized. For the suite that outlives the harness, an
  `expect-diagnostic: <phase> <code> <region>` header key (code, phase and region; message text
  stays in the snapshot). Also: a gate profile with debug assertions and overflow checks on, so
  the 19 internal invariants run on the corpus (`[profile.gate]`).
- **Keys and size (closing check T1, T2):** entries are keyed by module, span and node kind,
  never by `ExprId` or symbol number, so a pass that lowers in another order diffs clean. The
  corpus is stored as a digest per module, the negative suite, conformance and bank in full; on a
  digest mismatch the `milestone-6` binary is re-run on that module to show the diff. One corpus
  recording is measured before the format is fixed.

### F2. Diagnostics are prose built inside the passes (CLEAN-SLATE, BOUNDARIES, DATA, RUNTIME)
- **Wrong:** `Diagnostic { message: String, labels }` (`nuni_base/src/diag.rs:230`) keeps no facts;
  about 95 `format!` sites in syntax, canon, types and driver; types are rendered inside
  inference (`show_pair`, `display_type_within` in `nuni_ir`); the sort key breaks ties on text
  (`diag.rs:278`); `labels` has no producer or renderer; graph verdicts (`import cycle`,
  `blocked`) carry no diagnostic at all (open since M3, acceptance R1).
- **Evidence:** message size became inference work (462 MB, then 60 MB: `6dbc6f8` touched four
  crates, `839e451` two); one wording rule crossed four crates.
- **Cost:** `--message-format json`, `nuni lsp`, `fix`, `explain` and wording that diverges from
  Elm each need the facts; today each would parse strings.
- **Closing check:** shrunk. `Diagnostic` already carries kind, phase, code and span as data,
  which is what `--message-format json` (cargo's shape) and an LSP diagnostic need; a `Problem`
  enum with type snapshots cannot sit in `nuni_base` below `TypeTable` (T4). What stands is the
  backlog item: wording in one place, and the missing graph diagnostics.
- **Target:** each phase crate has one `messages` module that owns its wording and takes facts as
  arguments (names, spans, the bounded type pair `show_pair` builds); no `format!` of a message
  elsewhere; notes go in the existing `labels` field; `fixes` arrive with `fix`; the sort keeps
  breaking ties on the rendered text, so order never follows symbol numbers (T3). Now, apart:
  an `IMPORT_CYCLE` diagnostic on each member and a "blocked by" note on each importer, and a
  debug assertion that every non-`Accept` verdict has a diagnostic (open since M3: R1).

### F3. The CST has no declared shape (CLEAN-SLATE, BOUNDARIES)
- **Wrong:** 63 views, 11 with accessors, which return untyped `NodeId`s (`nuni_syntax/src/
  ast.rs`); canonicalization re-derives node interiors from token kinds (`own_token`,
  `type_head_tokens`, "`infix` lexes as a lower name: the associativity is the next one"),
  26 `children()` calls, about 75 `SyntaxKind` dispatches; the driver and the fuzz target extract
  header and import names raw. `children()` is public and allocates.
- **Evidence:** parser and canonicalization changed together in 14 commits (`37ec3df`, `7b2600d`,
  `5e90118`, …); a moved token is no type error, `own_token` returns `None` and recovery runs.
- **Cost:** the formatter (next), the tree-sitter oracle, LSP highlighting and `nuni doc` would
  each copy the shape knowledge again; every grammar change of divergence edits it by hand.
- **Closing check:** shrunk. Ten of the 14 co-changes are the M1–M2 build-out; four since M3.
  The cost that remains is the formatter's, next.
- **Target:** a hand-written table of node shapes in `nuni_syntax` (per kind, its token and child
  slots) and typed accessors written against it in `ast.rs`, no generator; a test that the
  parser's output matches the table on every conformance, bank and corpus module;
  `children()` crate-private; canonicalization, the driver and the fuzz target read accessors
  only. A generator waits until divergence churns the grammar.

### F4. The serial barrier, two pools, and a session-wide field rank (all five lenses)
- **Wrong:** analysis cannot start until every module is parsed: the interner merge is serial
  in sorted order (D8), `field_rank` ranks every session symbol by string before phase 3
  (`nuni_types/src/lib.rs:84`), cycles are computed up front; two pools each with a queue, a stop
  guard and a panic policy (`crawl.rs`, `schedule.rs`); one module copied through `Parsed`,
  `Read`, `Slot`. Record field order has two truths: tables sort by symbol number, inference by
  rank, freeze and import re-sort between them (O3: 41% of rec-imported-poly), the rank is the
  field's identity, and an unranked symbol silently compares as a repeat (`store.rs:117`).
- **Evidence:** the CP5 simulation (overlap saves 7.5–8.6 ms of 33.5 on noredink-ui); audits O3,
  O5; the two stop guards needed two never-hang tests (M6 CP4 B2).
- **Target:** record fields ordered by text everywhere (a per-symbol order key kept by the
  interner: an 8-byte prefix, the full string on ties), one canonical order in tables and
  inference, `field_rank` deleted; an append-only interner (local tables merged as each parse
  ends); one pool with parse and analyze jobs, a module analyzed when it and its imports are
  done, cycles decided from what the pool leaves; one per-module record instead of three.
  Symbol numbering then depends on scheduling: I12 already makes it unobservable, and the seeded
  mode stays as its test (decision D-1).
- **Closing check:** downgraded to `fix before the first performance pass`. All of the evidence
  is speed, which the owner's order puts after the elegance phase; the repeat hazard is
  unreachable while phase 3 holds `&Interner`; and the change would end two Holds (read-only
  interning by types, no lock after phase 2) and need a concurrent std-only interner (T5). In the
  elegance phase: one per-module record instead of `Parsed`/`Read`/`Slot`, one shared queue and
  stop guard for the two pools, and a debug assertion that the rank covers every field. The
  performance pass first measures the smaller alternative: frozen tables sorted by the rank too.

### F5. No module-level entry point (BOUNDARIES, VERIFICATION, RUNTIME)
- **Wrong:** the per-module pipeline is assembled by hand three times (`schedule.rs:282`,
  `nuni_types/src/lib.rs:316` for its 37 tests, `fuzz/fuzz_targets/analyze_no_panic.rs:53`), each
  building `ModuleInput`/`TypesInput`, the rank and the default imports; the fuzz target
  re-implements import resolution ("As the driver: …").
- **Evidence:** the M5 split left three callers deciding the no-`Limit` rule (`6b46292`); five
  commits changed all three copies together.
- **Target:** one public `nuni_driver::analyze_module(&ModuleJob) -> ModuleOutput`, used by the
  pool, the fuzz target and a pipeline test suite in `nuni_driver/tests`; `nuni_types` keeps
  HIR-level unit tests and loses its dev-dependencies on syntax and canon; a purity test checks
  every module alone against the project run's interfaces.

### F6. Elm's build model is keyed on package names in five places (BOUNDARIES)
- **Wrong:** kernel status from the author string (`nuni_driver/src/lib.rs:283`, `imports.rs:137`,
  slots), elm/core decided by name (driver and `nuni_canon/src/lib.rs:779`), the trust ceiling,
  `shadowed_by`/`hidden` interpreted by the CLI's listing and exit policy, `Project` owned by the
  driver so loaders depend on the compiler, two loaders with two JSON readers.
- **Evidence:** `ce73ad6` (shadowing) touched loader, driver, CLI and canon; `addf1da` base,
  driver, loader and CLI.
- **Target:** `Package` carries facts (`kernel`, its prelude imports, whether its types are
  trusted, its kernel modules); the driver and canonicalization read facts, never names; the
  listing and exit policy is a driver function the CLI calls. `Project` stays in the driver
  (moving it buys nothing until nuni's own project format exists).
- **Closing check:** downgraded to `fix before nuni's own project format`: the name-keyed code is
  what that format replaces, and until then every change must keep Elm's behaviour byte for byte.
  In the elegance phase: the listing and exit policy moves from the CLI into the driver.

### F7. Resource bounds are per walk, with different failure behaviour (RUNTIME)
- **Wrong:** depth limits 512, 1,000 and 10,000 in eight walks; three cut silently to a poison
  type or "equal" (`builder.rs`, `import.rs`, recheck's `eq_in`), and poison unifies with anything;
  nothing checks the stack itself, and an overflow aborts past `catch_unwind`.
- **Evidence:** four probes of the predicted failures all behaved (`target/review-probes`: a
  1,002-arrow alias, a 100,000-deep alias chain, a 1,001-deep nested alias, a 1,200-alias chain
  across modules): the parser's 512 and the 10,000 limits stop them first. So no live wrong
  verdict, but the guarantee rests on the order of the limits, not on a rule.
- **Target:** one `Limits` vocabulary type in `nuni_base` (depth, work budget, a cut that always
  records a `Limit`, or a `RecheckError` in recheck); every recursive walk enters through it.
- **Closing check:** downgraded to local fixes: the builder's and `import_type`'s cuts record a
  `Limit` through their callers, recheck's `eq_in` returns an error instead of "equal" past its
  depth, and a test pins the order the guarantee relies on (parser 512 < builder 1,000 < inference
  10,000). The shared `Limits` type is a style choice for step 7.

## Target and migration
The target keeps the crate graph, the CST and HIR layouts, the hash-consed types, the pure
driver and recheck as they are (Holds), and changes what F1–F3, F5 and the local parts of F4, F6
and F7 name. Each step leaves the system working, gated by the snapshot from step 1 on plus every
existing gate, in the gate profile.
1. **The safety net** (F1): the self-snapshot and its diff, the gate profile, black-box tests for
   the six re-plants behind internal APIs, recheck and I8/I12 run by `nuni_suite` on conformance
   and the bank; and the import-cycle diagnostics (F2's R1, an intended output change recorded in
   the snapshot). Small.
2. **Vocabulary and limits:** the backlog's inference scratch type, `rng` out of `nuni_base`, one
   Tarjan, `nuni_ir`'s file split, F7's three local fixes and the limit-order test. Medium.
3. **Syntax shapes** (F3): the shape table, accessors, the conformance check; canonicalization,
   driver and fuzz onto accessors. Medium. Early: the step most likely to show the target wrong.
4. **Messages** (F2): one `messages` module per phase, wording byte-identical (the snapshot
   proves it). Medium.
5. **Seams** (F5, F6's policy, F4's one record and shared pool machinery): `analyze_module`, the
   pipeline tests, the listing and exit policy in the driver. Small to medium.
6. **Every line**: inference, exhaustiveness, recheck, CLI, suite, harness, fuzz and perf read
   and reworked to the conventions; each phase module opens with its algorithm and citations.
7. **Close:** re-measure the gate projects (D-2 rests on 34–49 ms) and record the result.

What waits until after the phase (T6): formatter parity, M7, the open acceptance items R3, R6,
R7 and D3, F4's interner and pool (the first performance pass), F6's facts (nuni's own project
format), per-module incremental identity (D-2).

## Holds
- The crate graph: one direction, each boundary enforcing something (types and recheck never see
  syntax; recheck shares only `nuni_ir`); nothing to merge or split.
- Tokens as SoA with trivia as tokens, the 16-byte postorder CST, one generic lexer over SIMD and
  scalar scans: lossless by construction, enough for a comment-preserving printer.
- The SoA HIR with `extra` ranges and size asserts; the hash-consed `TypeTable`; interfaces with
  self-contained frozen tables naming constructors canonically.
- Per-module purity: analysis reads only its slot, the interner and its imports' interfaces; the
  driver does no IO; phase 3 gets `&Interner`, so read-only interning is enforced by types.
- Panic containment and locking: `catch_unwind` per job, stop guards, no nested locks, an
  interface published before its dependents run.
- Recheck as an independent trusted checker: after the harness, the only oracle below top level.
- Persisted formats are in-repo text with a parser and a printer; nothing is in the field.
- A full check is 34–49 ms on the gate projects, so an LSP can re-check a project per edit: per
  -module incremental identity is not needed now (decision D-2).

## Passed on
- **Cleanup** (into the step that touches the file): the crate-graph test moves from the harness
  to `nuni_suite`, with dev-dependencies; the Unicode table generator moves out of the harness;
  `Options::inject` and `interner_seed` behind a test feature; an allowlist of the `nuni_ir`
  items recheck may use; `expr_children`'s `_ =>` made exhaustive; the fuzz target reads
  `tests/prelude`; `Import::module` duplicates `interface.module`; `RecordType::written_ext` is
  port scaffolding in the core type; recheck recomputes ground bits the tables carry; `Internal`
  diagnostics with span 0 and no location; the interner's `expect` in phase 2; recheck takes
  builder schemes as axioms (state it); the architecture's syntax signatures, Interface shape,
  field rank and D16 text are out of date; `Parsed`/`Read`/`Slot`; two `Version` types; `fn repo()`
  in five tests.
- **Optimize** (after the elegance phase): `TypeTable` stores each node twice (dedup key) with a
  heap allocation per node; `module.bytes.clone()` per source (memcpy 4%); field order costs
  (measured in step 6).
- **Bugs:** the debug-build stack overflow in `elmo.rs` (harness, open since M4); the CLI calls
  `display_type` on the 8 MiB main thread (`main.rs:275,307`; F7 makes it a `Limit`).
- **Additive, before `nuni doc` and LSP:** definition spans and doc comments in interfaces.

## Decisions
- 2026-11-29, owner: act on the findings without a further round of questions; the measure is
  "the best foundations possible for everything written down in `docs/`".
- D-1 (the owner's standing decision applied; D8 OPEN): symbol numbering may depend on scheduling;
  I12 keeps output independent of it, and the seeded mode stays as its test.
- D-2 (measured): no per-module incremental identity now; the LSP re-checks per edit (34–49 ms).
  Fix before incremental checking: session-stable `ModuleId`s and item keys.
- D-3: M7 (the self-sufficient suite) runs after the elegance phase, on the final code; step 1
  brings forward what the rewrite needs (the snapshot, black-box re-plant tests, recheck and
  I8/I12 in the suite). Re-plants are re-derived after each rewrite where the fix stays one site,
  as `tests/replant/README.md` already records for M4 (D20 unchanged).
- D-4: header regions stay in Elm columns until divergence (one scripted rewrite then, citing a
  legacy decision); exit codes stay 0/1/2 (`docs/after-parity.md`).

## Review history
- 2026-11-29, first review (`19e9f5e`): five lenses (CLEAN-SLATE, BOUNDARIES, DATA, RUNTIME,
  VERIFICATION) raised 21 foundation candidates; merged into 7 findings (F2 and F4 seen by four and
  five lenses), 4 measured (no wrong verdict from F7's probes; D-2's full-check time), about 25
  items passed on, 6 rejected or absorbed. The SKEPTIC closing check upheld F1 and F5, shrank F2
  and F3, moved F4 and F6 behind triggers, made F7 local, and added T1–T7 to the target.
