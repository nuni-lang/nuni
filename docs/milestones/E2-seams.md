# Milestone E2: seams

## Goal
One per-module path, before the crates are reworked one by one (architecture E2). The pool, the
fuzz target, the pipeline tests and, later, the LSP analyze a module the same way: one function
composes canonicalization and types, and one job builder resolves imports and merges names. The
driver keeps one record per module, its two pools share one queue and stop guard, and the CLI's
listing and exit policy is a driver function the snapshot records. No output of nuni changes,
except a fix the field-rank assertion forces (a stated change; see the per-module path).

## Scope
- Builds: `nuni_driver`'s module record, `pool` module, `analyze_module`, `Session` (the job
  builder for callers outside the pool), `listing`; the fuzz target and `nuni_driver/tests/
  pipeline.rs` on them; the purity test; never-hang and purity re-plants; the recorder's
  listing entries (format 3).
- Not: the CST accessors (E4), canon's or types' internals (E5, E6), the graph's `Note`
  diagnostics (E7), any output change but that fix.

## Current state
- Per-module records: `Parsed<'s>` (phase 1, with the `LocalInterner` borrowing the sources),
  `Read` (after the merge: `slot` added, `local` and `imports` dropped), `Slot` (phase 2's 18
  fields) (`crates/nuni_driver/src/lib.rs:423-488`); `check_on_this_thread` re-packs each into
  the next. The per-module decisions are split: `decided`/`recover` in phase 2
  (`lib.rs:694-753`), Blocked and the Counted/Recovering/Alone handling in `schedule.rs:162-280`.
- Pools: `crawl.rs` (phase 1: lazy worker start by queued bytes, `StopOnPanic`, `stop`) and
  `schedule.rs` (phase 3: fixed workers, three job lists, its own `StopOnPanic`, `stop`); the
  injected panics `crawl_panic` (`crawl.rs:189`) and `schedule_panic` (`schedule.rs:159`) sit in
  each loop; `robustness.rs`'s `a_panic_outside_a_job_crashes_the_check_and_never_hangs` checks
  both under a 60 s timeout.
- The composition is `schedule::analyze` (`schedule.rs:283`), private. The fuzz target
  (`fuzz/fuzz_targets/analyze_no_panic.rs`) re-does it by hand: its own parse, import resolution
  by name (unknown names to `ModuleId(u32::MAX)`, no Imports diagnostics), merge and field rank.
  `nuni_types`' 34 pipeline tests do it again through `analyze_src` (`crates/nuni_types/src/
  lib.rs:321`), hence its dev-dependencies on `nuni_syntax` and `nuni_canon`.
- The field rank is computed once per check (`schedule.rs:71`); an unranked symbol reads as
  `u32::MAX` (`nuni_types/src/infer/store.rs:116-118`), silently.
- The listing (which modules are printed, as what, and the exit code) is inline in the CLI
  (`crates/nuni/src/main.rs:335-377`); its "not hidden" rule is repeated in the recorder
  (`nuni_suite/src/snapshot.rs`, `listed`) and the harness (`nuni_parity/src/run.rs:488`). The
  snapshot records each listed module's verdict; nothing records which modules' diagnostics are
  printed, or the exit code.

## Design
### One module record
`Module` (in `lib.rs`): every per-module fact, filled phase by phase: phase 1's tree, name,
diagnostics, written imports, `ok`, `analyzable`, `panicked`, line index; phase 2's package,
file, canonical name, source, resolved imports and targets, default imports, kernel flag,
`decided`, `recover`, `hidden`, `shadowed_by`, `through`, `trusted`. The file-local tables are
not in it: the crawl returns them beside the records (`Vec<Option<LocalInterner<'s>>>`), the
merge consumes them, then the unread modules are dropped (so a record's index is its
`ModuleId`; `FileId` stays the sorted index) and the sources move into the records, so `Module`
has no lifetime and is never re-packed.

### One pool
`pool.rs`: the state both pools share, a `Mutex` and `Condvar` around a phase's own queue plus
`stop`, `running` and `started`; `StopOnPanic`; worker start on a 64 MiB stack; the wait loop
("take a job, or leave when the phase is over or stopped"). Each phase supplies its job lists,
its end condition and its spawn policy (the crawl starts workers lazily by queued bytes, phase
3 starts a fixed number). The injected outside-a-job panic sits in the pool's step that records
a finished job, while that job still counts as running: `Inject::bookkeeping_panic:
Vec<(Pool, String)>` (`Pool::{Crawl, Analyze}`, by module name) replaces `crawl_panic` and
`schedule_panic`. `robustness.rs` keeps one case per pool, each its own test.

### The per-module path
- **One decision.** `decide` (in `lib.rs`): from a module's facts (syntax, analyzability,
  shadowing, cycle membership, import problems, `through`) and its imports' verdicts, either a
  verdict or an analysis kind (`Counted`, `Recovering`, `Alone`), and from the analysis the
  verdict (the trusted rule, `Alone`'s error filter). Phase 2, phase 3 and `Session` call it;
  the rules are today's, moved.
- **`analyze_module(job: &ModuleJob<'_>) -> Analyzed`** (pub): canonicalize, then types, under
  `catch_unwind`, through the job's `through`, on the caller's stack, which must be a big one
  (`nuni_base::STACK_SIZE`: the pool's workers are; it starts no thread of its own). `ModuleJob` carries the module's
  id, file, source, tree, interner, canonical name, kernel flag, default imports, imports with
  their interfaces, field rank, `through`, `retain`, and (hidden) the analysis faults
  (`Inject::panic`, `Inject::limit`, raised inside the `catch_unwind`). Phase 3 calls it.
- **`Session`** (pub): a checked project (its package listing, verdicts, interfaces, interner and
  field rank). `Session::new(project, result)`; `Session::empty()` (one application package with
  no dependencies). `Session::analyze(&self, bytes, package, through) -> SessionOutput`, on a big
  stack:
  - `package` is a package index of the session's project; the module is named by its header
    (as a standalone file) and stands in for any module of that name there, taking its
    `ModuleId` (or the next free one when there is none) and, in the cycle search, its edges in
    place of the old module's; outside the root package `through` is capped and the module
    trusted, as in phase 2;
  - its imports resolve through `imports::Scope` over the session's listing plus the module, its
    cycles through `imports::cycles`, its verdict through `decide` with the session's verdicts
    for its imports (a self-import is a cycle: `ProjectError`; a shadowed name: `Blocked`). An
    import of a listed module the session's check never read (it has no verdict) is `Blocked`
    with no analysis; debug builds assert it does not happen, and the session's callers build
    sessions that read every module they can import (below);
  - its names merge into a per-call copy of the session interner, the field rank is computed
    for that copy, and `analyze_module` runs when `decide` says so. Nothing joins the session,
    so every call starts from the same state (a fuzz find reproduces from its input).
  - `SessionOutput`: the module's `ModuleId`, verdict, sorted diagnostics, typed IR, interface,
    the call's interner (to resolve names), and `deps()`: the session's interfaces with the
    output's own at its id, as recheck reads them.
- **Field-rank coverage.** `analyze_module` debug-asserts that the rank covers the interner, and
  `nuni_types`' rank lookup that it holds the symbol (no silent `u32::MAX`). Decision rule: if
  it fires on a snapshot input in the gate profile (a placeholder symbol, as E1 CP4's), fix the
  producer in E2 as a stated change in a commit of its own, re-recorded under D21 apart from the
  format-3 re-record; never weaken the assertion.
- **The fuzz target**: one `Session::new` over a checked application over the prelude whose
  `Main` imports every module elm/core and elm/json expose (so each is read), then
  `session.analyze(input, root, Main)` per input, asserting no `Internal` and, when accepted,
  recheck against `output.deps()` and no poison. (Inputs are header-named, as a standalone file;
  the snapshot's frozen fuzz entries go through `check` as source-directory modules, so the two
  differ on headerless inputs.)
- **The pipeline tests** move to `crates/nuni_driver/tests/pipeline.rs` through
  `Session::empty().analyze(..)`; `nuni_types` drops its dev-dependencies on syntax and canon
  (`crate_graph.rs` gains that check).

### Purity
`crates/nuni_suite/tests/purity.rs`, run in the gate profile (release with debug assertions):
for every
conformance test and bank program, every root module the pool analyzed (verdict not
`Reject(Syntax | Imports)`, `ProjectError` or `Blocked`; not hidden or shadowed) is analyzed
again by `Session::new` over the project checked (with the full run's `Options`) with the root
package reduced to the module's transitive imports, then `session.analyze(its bytes, root, through)` with the full run's `through`. Its verdict, diagnostics
(span offsets, kind, phase, code, message, labels) and types (self-snapshot `type` and `expr`
values) must equal the full run's. So purity also shows `Session` agrees with the pool. At
least 50 modules must have a closure smaller than their package (the measured count is logged).
`tests/replant/E2-purity.patch` plants a dependence on the path both share (analysis reading a
name that only an unrelated module interns, so only the reduction exposes it) and must fail it.

### Listing and exit policy
`nuni_driver::listing(project, result) -> Listing`, the one "listed" rule (the CLI, the
recorder and the harness use it): per listed module (not hidden), in result order, whether its diagnostics are printed and its line (`Root(verdict)`,
`Shadowed(dependency)`, `Dependency(verdict)`, `DependencyTypeErrors`, or none), and the exit
code (0, or 1 when a module not shadowed is not `Accept`). The CLI renders it unchanged
(`cli.rs` passes untouched). The recorder records it per project (`listing` entries; format 3,
re-recorded in a commit of its own, D21).

## Data layout
`Module`'s fields are `Slot`'s and `Parsed`'s, no more; the records are one `Vec<Module>`
indexed by `ModuleId` (the modules read, in the sorted order).

## Invariants & verification
- The self-snapshot clean at every checkpoint (`self-snapshot check`, the gate profile); the
  mutant manifest matched; re-plants and planted changes reported.
- Never-hang: `tests/replant/E2-stop-guard-crawl.patch` and `E2-stop-guard-analyze.patch` (the
  shared `StopOnPanic` disarmed) each make their pool's never-hang test fail.
- Purity as above, with its planted dependence.
- The field-rank assertions on in the gate profile and the debug fuzz build.
- `cli.rs` passes unchanged; `robustness.rs` too, but for the never-hang test split per pool and
  the renamed injection field.

## Performance workloads
None added. The record and the pool are on the measured path: `perf/ab.sh milestone-E1 HEAD` on
the small workloads (lesson M6: thread starts cost 5–17% there) at CP2 and the close, and
`perf/scaling.sh` and the benchmark at the close; a regression past the noise is a revert or an
explanation.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| E2-D1 | `Session` resolves through `imports::Scope` over its listing plus the new module | resolve by name against interfaces (the fuzz target's way) | one resolver: package scopes, ambiguity, kernel modules and Imports diagnostics as in `check` | OPEN |
| E2-D2 | Per call, the session interner copied and its rank recomputed | extend the session in place | a call must not depend on earlier calls (fuzz reproduction, the LSP's re-analysis); ranks order every symbol by string, so an extension is a sort anyway; the LSP may revisit the copy's cost | OPEN |
| E2-D6 | Phase 2, phase 3 and `Session` share `decide` | the session analyzes whatever parses | one per-module policy; purity then checks `Session` against the pool | OPEN |
| E2-D3 | Local tables beside the records, not in them | a lifetime on `Module` | the sources move into the records after the merge; a borrow inside the record forbids that | OPEN |
| E2-D4 | One pool with per-phase job lists and spawn policies | one generic job type | the phases' jobs differ (parse and resolve; three kinds of analysis); what they share is the waiting, stopping and starting | OPEN |
| E2-D5 | Purity and its loader in `nuni_suite` | in `nuni_driver/tests` | the suite has the prelude and the test loader | OPEN |

## Risks & mitigations
- **The pool merge slows phase 1 or 3.** Measured at the close; the spawn policies keep their
  current rules exactly. If a phase is slower past the noise, keep its loop and share only the
  guard and the start (record it).
- **A session's merge order changes symbol numbers for its callers.** I12 says no output depends
  on them; the purity test compares by string.
- **The fuzz target's verdicts change** (unknown imports are now errors, as in `check`): it asserts
  no panic and no internal error, which hold either way; its inputs still reach canon and types
  against the prelude through the default imports.
- **The pool merge falls back** (keeping a phase's own loop): the bookkeeping injection then stays
  in that loop, recorded as an amendment.

## Checkpoints
1. **One module record.** `Module` and the locals beside it; `Parsed`, `Read`, `Slot` gone.
   Accept: snapshot clean; robustness and CLI tests pass.
2. **One pool.** `pool.rs`; crawl and phase 3 on it; `bookkeeping_panic` per pool; the stop-guard
   re-plants. Accept: snapshot clean; each re-plant fails its test; robustness passes; the A/B
   on the small workloads within the noise.
3. **The per-module path.** `decide`, `analyze_module`, `Session`, the rank assertions; the fuzz
   target and `pipeline.rs` on them; `nuni_types` without syntax and canon dev-dependencies.
   Accept: the 34 pipeline tests pass; a 60 s run of `analyze_no_panic`; the snapshot clean in
   the gate profile; the crate-graph test's new check passes.
4. **Purity.** `purity.rs` and its re-plant. Accept: it passes; the re-plant fails it.
5. **Listing.** `listing`, the CLI on it, the recorder's listing entries and the re-record.
   Accept: `cli.rs` unchanged and passing; snapshot clean before the format change and after
   the re-record; the full gate green.

## Amendments
- CP3: `decide` lives in `decide.rs`, `analyze_module` in `analyze.rs` (the plan said `lib.rs`): each is its own concept, and `lib.rs` was 870 lines. `decide` is four functions (`decide`, `own_verdict`, `needs_imports`, `after_imports`) and `conclude`, since phase 3 applies the policy in two steps (before and after the imports finish).
- CP3: a session module keeps the file ID of a new file (past the sorted order), even when it stands in for a module: its name is known only after parsing; purity compares span offsets, not files. `Session::root()` added for callers that analyze in the root package.
- Cleanup: `analyze_module` and its job, faults and output are crate-private (the plan said
  pub): every caller outside the driver goes through `Session`, which is the LSP's entry
  point too; they become public when a second outside caller needs them. (The cleanup review
  flagged this as a planned interface changed; recorded for the owner, a one-line revert.)
- Cleanup: the session finds its module's cycle membership from the modules that reach it
  (one reverse search over the check's import edges, built once per session), not through
  `imports::cycles`: an import of its own that reaches it is a cycle, so one walk answers both
  that and which importers' verdicts are stale.
- CP5: the harness's dependency check reads `Line::Dependency`, which leaves out a shadowed
  dependency module (the old filter reported it as `Blocked`). Elm cannot build such a package
  (`Details.hs:579-581`: `crawlModule` gives `Nothing`, so `BD_BadBuild`), so no project Elm
  built has one.
- CP3: the fuzz target's session is built from the vendored prelude (`nuni_suite::load`), not the corpus cache, so it no longer silently runs without elm/core.

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES): 13 blockers, 6 distinct, all fixed: the bookkeeping injection keyed by pool (phase 3's was unreachable); `Session` specified (package index, header naming, per-call interner copy so calls never depend on each other, the shared `decide`, a verdict in its output); purity through `Session` (so it also checks `Session` against the pool), with a floor of smaller closures; the small-workload A/B (lesson M6); the record's fields and indexing; the rank assertion's decision rule. Also: the faults inside `analyze_module`'s `catch_unwind`, one listing rule for CLI, recorder and harness, the dev-dependency check.
- Round 2: all fixes confirmed; 3 new problems fixed: the stand-in's `ModuleId` and recheck's dependencies (`SessionOutput::deps`), `analyze_module` on the caller's big stack (no thread per module), the session's unread modules (the fuzz `Main` reads every exposed module; an unread import is `Blocked`, asserted absent). Also: both stop-guard patches named, purity in the gate profile with the full run's `through`, the rank-fix exception in Goal and Scope.
- Closing check (DRY-RUN): no blockers; four notes taken (the purity plant on the shared path, the reduced check's options, a stand-in's cycle edges, `through` and trust outside the root).
- blueprint final
