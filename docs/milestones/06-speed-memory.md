# Milestone 6: speed and memory gates

## Goal
`nuni_parity bench` (S4) checks every gate project with nuni and with each official release
(elm 0.19.1, 0.19.2, 0.19.3), and passes: nuni's cold full check is at least 10x faster than
the fastest release, and its peak RSS is below that release's. The adversarial workloads stay
linear or n log n (the exponential one within I5), and every earlier gate still passes.

## Scope
- Builds: releases pinned by hash, `bench.toml`, `mega`, `bench`, `--jobs`, a trace, and the work between nuni and 10x.
- Not: verdicts, diagnostics or interface contents; any cache (LOCKED); parity against 0.19.2
  or 0.19.3 (timed, never compared); the M7 gates.

## Current state
- Spike (2026-11-29, load 0.8–1.3, Ryzen 9 5900X): cold, offline, `elm-stuff` deleted, caches
  filled. Elm (median of 5): `unshare -rn elm-<v> make <every module path>
  --output=/dev/null`. nuni (median of 20): `target/release/nuni check <dir>`.

  | Project | 0.19.1 | 0.19.2 | 0.19.3 | nuni | ratio to 0.19.3 |
  |---|---|---|---|---|---|
  | noredink-ui 35.9.3 | 320 ms, 1,571 MiB | 284 ms, 1,382 | 282 ms, 1,293 | 58 ms, 62 MiB | 4.9x |
  | elm-pages 12.4.0 | 445 ms, 1,721 MiB | 394 ms, 1,483 | 385 ms, 1,422 | 79 ms, 76 MiB | 4.9x |
  | noredink-ui, one thread | 639 ms | 566 ms | 582 ms | 136 ms | 4.3x |

  Memory passes by 20x; speed needs about 2x (28 ms on noredink-ui).
- Where nuni's 60 ms goes on noredink-ui (288 modules, 128k lines with dependencies; wall marks
  in a throwaway build, deleted): process start and exit outside `main` ~6 ms; load 7.7 (the
  loader reads every module of every solved package serially, `nuni_elm_project::read_modules`);
  parse 16.7, in six waves by import depth (99/65/51/33/22/8 modules, 2–4 ms each:
  `parse_wave`, `crates/nuni_driver/src/lib.rs:507`); phase 2 2; phase 3 20 (its own pool,
  `schedule.rs:192`); after phase 3 inside `check` 6; drops 1.4. A wave under 256 KiB runs
  inline (`BYTES_PER_WORKER`, `lib.rs:328`). Through Syntax: 32 ms at 4–24 threads, 52 on one;
  lexing is 66% of its 419 M Ir (scalar `significant` 30%, `advance_elm_col` 14%).
- The newer releases (hashes in `bench.toml` below) keep packages under `ELM_HOME/<version>/`
  and build from no 0.19.1-layout home (0.19.3 asks the network for the package list; 0.19.2
  dies, "thread blocked indefinitely in an MVar operation"); after one online `elm make` into
  an empty `ELM_HOME`, both build offline.
- The loader takes the newest installed version the first constraint it meets admits: a home
  with `elm/virtual-dom` 1.0.5 and 1.0.6 fails elm-pages.
- Only analysis has `catch_unwind` (a parse panic is re-raised, `lib.rs:366`); `Inject` too.

## Design
### Releases, homes and `bench.toml`
- `parity/bench.toml` (committed; changing it changes the gate; unknown keys are errors;
  `sha256` is of the gunzipped binary, as for 0.19.1):
  ```toml
  runs = 10
  warmup = 2
  max_load = 4.0
  releases = [    # 0.19.1's pin stays in oracle.rs; bench uses it from there
    { version = "0.19.2", asset = "elm-0.19.2-linux-x64.gz", sha256 = "c4db5a7ef59fc582a1df29c16383520015e9cefb0802e6eb49955e49211d7948" },
    { version = "0.19.3", asset = "elm-0.19.3-linux-x64.gz", sha256 = "9d6f0e16f0befe11b36a2baa3ecdabf341db0494e8ec1bd6d71f33acb12f088c" },
  ]
  projects = [
    { name = "noredink-ui", member = "NoRedInk/noredink-ui@35.9.3", gate = true },
    { name = "elm-pages", member = "dillonkearns/elm-pages@12.4.0", gate = true },
    { name = "elm-spa-example", member = "rtfeldman/elm-spa-example", gate = false },
    { name = "mega", gate = true, mega_hash = "<set by the first setup>" },
  ]
  ```
- Every tool runs on the same code: `bench setup` copies each project to
  `$NUNI_CACHE/bench/work/<project>/` with its `elm.json` narrowed to the corpus solution's
  exact versions (for `mega`, its own solution), and every release and nuni builds that copy.
- Homes are per (tool, project), each holding exactly that project's solution, so no
  resolver ever chooses between versions. Release `<v>` gets `bench/home-<v>-<project>/`,
  filled by one online `elm make` of a fill-only copy: an application `elm.json` listing every
  solution package (indirect ones included) as an exact direct dependency. The installed
  versions are then checked against the solution (M6-D1). That is the only network use besides
  the corpus fetch; without one, setup fails naming the release and project. nuni gets
  `bench/home-nuni-<project>/` from the corpus stager (`corpus/stage.rs`), which gains a
  persistent mode (published, not deleted on drop).
- Every home, `mega/` and work copy is built through `stage_then_publish` and carries a
  completion marker written last, recording the corpus snapshot; bench uses nothing without a
  marker for the current snapshot.
- Timing is always offline. Elm: `unshare -rn elm-<v> make <every module path>
  --output=/dev/null` in the work copy, `ELM_HOME=home-<v>`, `elm-stuff` removed first. nuni:
  `nuni check <work copy>`, `ELM_HOME=home-nuni-<project>`, from `target/release/nuni`. New:
  `nuni --version` prints `nuni <crate version> (release)`, or `(debug)` when
  `cfg!(debug_assertions)`; bench refuses a `(debug)` binary.

### `nuni_parity bench`
- `bench setup`: fetch and verify the releases, build `mega`, make the work copies, fill and
  check the homes. It records, per project, every release's exit status (must be 0) and nuni's
  stdout digest and accepted-module count.
- `bench [--project <name>]`: per project, every release at default threads and with
  `+RTS -N1 -RTS`, then nuni at default threads and with `--jobs 1`; `warmup` untimed runs,
  then `runs` timed ones. Every timed run is validated: elm exits 0 with no signal, nuni's
  stdout digest and accepted count equal setup's. A failed check is an error exit (2), never a
  timing. The report gives the median wall time, spread and largest peak RSS per command, then
  per project the ratio to the fastest release and pass or fail.
- Measurement: each timed run is spawned by a short-lived helper (`nuni_parity bench-exec
  <cmd>`) that times its child around a blocking `wait`, kills it from a watchdog thread on
  timeout, sends the child's output to a file (a pipe would fill), and reads its `ru_maxrss` through `nix::sys::resource::getrusage`
  (M6-D3). No `nice`, no polling. `unshare` execs elm, so the RSS is elm's.
- Load: before each command's batch, bench waits (up to 30 minutes) until the 1-minute load is
  below `max_load`, then measures; after the wait it measures anyway and marks the batch
  "under load". Only that pre-batch sample decides the mark, so bench's own runs never set it.
  Exit 0 when every gate project passes and nothing is marked; 1 when a gate project fails; 2 on
  a setup or run error; 3 when everything passes but something is marked.
- Results: one file per run, `$NUNI_CACHE/bench/results/<utc timestamp>-<commit>.json`,
  written with `write_atomic`, read by M7. Fields: commit, machine (CPU model, cores), and per
  command: tool, version, threads, median ms, spread, max RSS KiB, load, under-load mark.
- `bench parse` gains the 1M lines/s bar (exit 1 below it).
### `mega`
Built by `bench setup` into `$NUNI_CACHE/bench/mega/` from the corpus manifest, by the
architecture's rule: an application whose source directories vendor non-kernel packages, taken
in manifest order, skipping a package that shares a module name with one taken, collides with
an exposed module of a direct dependency, or whose dependency ranges share no version with
those taken; each dependency pinned to the newest version every vendored package accepts;
until the total reaches 150,000 lines. Then 0.19.1 builds it with the corpus stager's home for
its solution, then 0.19.2 and 0.19.3 with theirs. A failure naming a module drops that module's package, and selection resumes at
the same manifest position (refilling past 150,000); a failure naming no module is a setup
error that prints the output; more than 20 drops fails setup with the list. The project lists
its files as roots, with no `Main`. `mega_hash` (over the file contents and `elm.json`) must
equal `bench.toml`'s; the first setup prints it to be committed. `nuni_parity run` gains
`--elm-home <dir>`, so `mega` is compared in the home it was built with.

### `nuni check --jobs <n>`: threads, at least 1; default `available_parallelism()`; no short form.

### Timing trace
- `ProjectResult` gains `timings: Vec<PhaseTime>` (an Interfaces amendment to the
  architecture, in CP3's commit; the only field allowed to differ between runs, I8), `PhaseTime { name: &'static str, wall:
  Duration, busy: Duration, threads: u32 }`: `wall` the phase's elapsed time, `busy` the sum of
  the time workers spent in its jobs, `threads` the workers that ran any. The driver reports
  `parse` (parse and discovery), `resolve` (phase 2), `analyze`, and `finish` (from the last
  analysis to `check`'s return).
- `NUNI_TIMINGS=1` makes `nuni check` print them to stderr, one `timing <name> wall=<µs>
  busy=<µs> threads=<n>` line each, plus the CLI's own `load` and `output` lines and a `total`
  from `main`'s start. Documented in `perf/README.md`, not `--help`. The driver measures
  always (a few `Instant::now()` per job).

### Scheduling
The architecture's risk rule ordered instantiation, allocation, then scheduling; the profile
puts scheduling and the serial stages first (amendment, OPEN, M6-D4).
- One pool per `check`: a worker starts only when ready jobs outnumber idle workers, up to
  `threads`; `BYTES_PER_WORKER` is deleted. Decision rule: if W1 regresses beyond 3%, a worker
  also needs queued bytes above a threshold taken from the trace.
- Pipelined discovery: when a parse job ends, its imports are resolved against the package
  scopes and every module not yet queued is queued at once. A module is parsed at most once,
  and the set parsed depends only on the graph. Scopes are known from the loaded module lists,
  except for a standalone root (`in_source_dir: false`), which is named by its header: its
  scope is built after it is parsed.
- Phase 1 ends when queued equals parsed, under the queue mutex. Phase 2 stays serial, as the
  architecture says. Decision rule: if `resolve` is over 15% of `total` on a gate project after
  the pool change, merging and cycle detection move into the pipeline (architecture amendment,
  with the trace).
- Panics: every job runs under `catch_unwind`, parse jobs included. A parse panic gives the
  module an `Internal` diagnostic and verdict, as an analysis panic does; its imports are not
  followed and its importers are `Blocked`. Any panic outside a job (in a worker's queue
  bookkeeping, phase 2 or the coordinator) sets a stop flag and wakes every worker (`notify_all`); the scope then joins and the panic is
  re-raised, so the process crashes visibly, as today, and never hangs.
- Loading: the loader reads files in parallel on std threads, as many as `--jobs`, still
  before `check` (the loader gains a thread-count parameter); a read failure reports the first
  in walk order, as today. The driver still does no IO.
- The end of `check`: `finish` (6 ms) and the drops (1.4 ms) are serial today; making them
  cost proportional to the output or parallel is CP5 work. Not freeing memory at process exit
  is allowed in the bin only.
- Unchanged: 64 MiB stacks (I5), interfaces published before release, sorted outputs (I8).

### Per-module work
After the pool change, profile-led until the gate passes on every gate project with a 10%
margin, ordered by share of `total` in the trace and, within `analyze`, by the modules on the
longest dependency chain. Known candidates: the lexer's scalar fallback and column work,
interning, the perf log's deferred inference items. One change per commit with its evidence
(`/optimize` rules).

## Data layout
One job queue for both phases behind the existing mutex; its shape is the implementer's.

## Invariants & verification
- I8: `crates/nuni_parity/tests/determinism.rs` keeps its coverage, now through the new pool;
  a new CLI test compares `nuni check` bytes (stdout and stderr) at `--jobs` 1, 2, 4 and the
  default over the conformance projects and three corpus members, and five runs at the default.
- Every gate after every kept change, unchanged: conformance, the negative suite, the corpus
  and stripped corpus with identical counts, recheck, fuzz at the short budget.
- Panics and draining: `Inject` gains a parse panic (by module) and a phase-2 panic. The
  robustness tests check that a parse panic gives `Internal` and `Blocked` importers and the
  pool drains, and that a phase-2 panic crashes the process and never hangs, each under a 60 s
  timeout. A module with many importers is parsed once. `crates/nuni_driver/tests/robustness.rs`'s
  wave test is renamed to what it now checks.
- Bench: `bench.toml` parsing (a wrong hash and an unknown key rejected); the gate decision on
  fixed numbers (pass, fail, under load); a run whose elm exits non-zero, or whose nuni digest
  differs, is an error, not a timing; `bench-exec` measures a child touching a known 200 MiB at
  200–230 MiB; two setups over one snapshot give one `mega_hash`; a home without its marker is
  refused.
- Adversarial: `perf/scaling.sh` runs every architecture adversarial workload at 1x, 2x, 4x and
  8x under callgrind, each through a named generator (the alias case is
  `rec-imported-{closed,ext}`, which `recgen.py` extends to 8x; `rec-imported-poly` is bounded
  by I5's per-use budget, not by growth, and is excluded). Every size parameter doubles
  together (so a product term grows 4x), and a workload fails above 2.3x per doubling. The
  1,000-importers workload is also run with only the interface doubled: per-importer Ir,
  (Ir(project) − Ir(the interface module alone)) / importers, must not grow by more than 10%. The exponential let workload must end in `Limit` within I5. Missing generators are added
  to `perf/gen/`: 10,000 modules in a chain, and 1,000 importers of a 10,000-value module
  (today's top out at 800 modules and 200 importers).

## Performance workloads
- The gate projects under `bench`; the 113 existing workloads A/B against `milestone-5`
  (`perf/ab.sh`), no unexplained regression beyond 3%.
- Budgets: per gate project, nuni ≤ 0.1 × the fastest release's median wall time and below its
  peak RSS; lex+CST ≥ 1M lines/s; adversarial growth ≤ 2.3x per doubling.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M6-D1 | Release homes filled by one online build of exact-version copies, checked against the solution, then timed offline | reproduce each release's cache layout by hand; time online | The spike: neither newer release reads a 0.19.1-layout home and their layouts are undocumented; exact versions keep every tool on the same code | OPEN |
| M6-D2 | nuni benchmarked on a corpus-staged home of the solutions | teach the loader to solve ranges | Solving belongs to the project format that replaces `nuni_elm_project` after parity | OPEN |
| M6-D3 | Peak RSS from `getrusage(RUSAGE_CHILDREN)` in a per-run helper, through the `nix` crate (added to `nuni_parity`'s allowed crates; architecture line amended in CP1's commit) | `libc::wait4` (needs `unsafe`, denied outside `nuni_base` and the lexer); cgroup `memory.peak` (counts page cache); polling `/proc` (racy) | Safe API, exact; a fresh helper per run makes the children's maximum that run's | OPEN |
| M6-D4 | Scheduling and the serial stages before inference work | the architecture risk rule's order | The spike: about 40 ms of 60 is load, waves, finish and drops, over the 28 ms budget | OPEN |
| M6-D5 | One pool and pipelined discovery; phase 2 stays a barrier; parallel reads inside the loader | one pipeline with no barrier; reads in the driver (breaks its no-IO rule) | Smallest change that removes the waves; the decision rule moves the barrier only on evidence | OPEN |
| M6-D6 | `--jobs`, long form only | `-j` | The agreed CLI style; the architecture's `-j1` names the setting, not the spelling | OPEN |

## Risks & mitigations
- **10x is not reachable while dependencies are checked from source** (on noredink-ui, 189 of
  288 modules are dependencies, which Elm loads as artifacts). Decision rule: if after CP4 and
  three kept CP5 changes the best gate project is below 8x, and the trace shows dependencies on
  the longest chain, stop and report to the owner with the trace, the per-phase shares and the
  options. The measurement rule is the owner's (LOCKED).

## Checkpoints
1. **Releases and the bench harness.** `bench.toml`, the fetch, homes and work copies, `bench
   setup` without `mega`, `bench`, `bench-exec`, the results files, `nuni check --jobs`, the
   `bench parse` bar, `nuni --version`, the stager's persistent mode. Files: `crates/nuni_parity/src/{oracle.rs,corpus/bench.rs,main.rs}`,
   `parity/bench.toml`, `crates/nuni/src/main.rs`. Tests: the bench invariants, the `--jobs` CLI
   test. Accept: `bench --project noredink-ui` prints six release rows and two nuni rows, each
   release's median within 15% of the spike's and nuni's within 15% of 58 ms.
2. **`mega`.** Assembly, the drop loop, `mega_hash`, `run --elm-home`. Tests: determinism,
   ≥ 150,000 lines, 0.19.1 accepts it. Accept: `nuni_parity run --project <mega> --elm-home
   <its home>` gives 0 mismatches through Main, and `bench` prints `mega`'s rows.
3. **Trace, baseline and scaling.** `PhaseTime` and `NUNI_TIMINGS`, `perf/scaling.sh`, the
   missing generators. Record the baseline `bench` and each gate project's trace in
   `docs/perf-log.md`, with `outside main` (bench median − trace `total`) ranked as a phase. Accept: the trace's phase walls sum to within 10% of `total`; every
   adversarial workload within its bound, or each failure listed with its counts as a CP5 item.
4. **One pool, pipelined discovery, parallel loading, panics.** The Scheduling design, with
   the decision rule evaluated and recorded. Tests: I8, the panic and drain tests, parse-once.
   Accept, on noredink-ui at default threads (medians of 20): the `load` line ≤ 3 ms; `parse`
   wall ≤ 6 ms with busy / wall ≥ 4; no A/B regression beyond 3% on the 113 workloads; every
   gate's counts identical.
5. **Per-module and end-of-run work, until the gate passes.** Profile-led changes, each its
   own commit and log entry. Accept: `bench` exits 0 on this machine with every gate project at
   ≥ 11x, and no A/B regression beyond 3% without evidence.
6. **Close-out.** Freeze M6's new tests, add `regress:` tests and re-plants for its bugs.
   Accept: the full gate, `bench` exit 0, `scaling.sh` clean.

## Amendments
- CP1: one work copy per release, not one per project (`bench/work/<version>/<project>`): 0.19.2
  and 0.19.3 refuse an application whose `elm-version` is `0.19.1` ("ELM VERSION MISMATCH"),
  so an application's copy names its release. The copies differ in that field only, and nuni
  checks 0.19.1's. The fill copies name their release the same way.

- CP2: the drop loop builds with 0.19.1 only. The newer releases then build `mega` in setup's
  usual offline check, where a rejection is a setup error naming the module. None rejected
  it: 159,002 lines, 48 dependencies, no drops, all three releases accept it. A package that
  another vendored package depends on is never vendored itself, and one whose solution would
  include a vendored package is skipped (the plan's collision rule, applied both ways).
- CP4 (evidence, named to the reviewer): two of CP4's own bars are missed, the milestone's gate
  unchanged. `load` is 4.0 ms (bar 3): reading the same 323 files serially costs 2.3–3.3 ms
  and walking their directories 2.2 ms on this btrfs; the loader now walks each package and
  reads each file in parallel (8.0 → 4.0 ms). `parse` wall is 6.5 ms (bar 6) with busy / wall
  13: the jobs' summed time doubles from 8 to 24 threads (45 → 86 ms), contention rather than
  waiting, since parsing every file up front (no import chain at all) gave 6.0–7.6 ms. 12
  threads beat 24 on the whole check (33–34 against 37–39 ms): defaulting to physical cores
  and the contention are CP5's first items. Two pools, not one: phase 3 keeps its pool, as
  phase 2 is a barrier between them (the trace: `resolve` is 5.6% of `total`, under the
  15% rule) and a second spawn costs nothing measurable. A worker starts only when queued
  source passes 64 KiB per running worker, and the loader's passes by package and file
  counts (the first A/B: small workloads +5–17% from thread starts). Lazy workers also start
  when a job is taken, so two large roots parse in parallel from the start.
  The loader's first error changes when a project has two problems: the solution is now
  computed before the walks, and every walk before any read, so a read error in an earlier
  package wins over a walk or `elm.json` error in a later one (one problem: the same error).

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES): 15 blockers (8 distinct), all fixed: panics in one pool (`catch_unwind` on every job, a stop flag, injected parse and phase-2 panics); validated timed runs; exact-version work copies; staged homes and results; a defined trace and measurable CP4 criteria; exact commands with no `nice` or polling; a load wait before each batch; `mega`'s home and `run --elm-home`; RSS without `unsafe` (`nix`). A spike split the serial time (load 7.7, waves 16.7, finish 6, drops 1.4 ms). Cut: the queue layout. From the non-blocking findings: parallel reads in the loader, standalone roots, the determinism test's place, lazy workers instead of `BYTES_PER_WORKER`, `mega`'s refill, the results fields.
- Round 2: 3 new blockers, fixed: per-(tool, project) homes (a shared one brought back the virtual-dom clash), fill-only copies pinning indirect dependencies (spike: today's online fill matches noredink-ui's 35-package solution for both releases), `nuni --version`, named scaling generators with a per-importer formula. Also: the stager's persistent mode and snapshot marker, `timings` as an Interfaces amendment outside I8, the loader's thread count, workers started only when needed, `mega` built by every release.
- Closing check (DRY-RUN): no blockers; five notes applied in place (time outside `main` measured, any panic outside a job stops the pool, a fallback rule for lazy workers, the loader's thread count, output to a file in `bench-exec`).
- blueprint final
