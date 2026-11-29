# Milestone E1: the safety net

## Goal
Every later elegance milestone can be told apart from a behaviour change. A recorder captures
everything nuni outputs on a fixed set of inputs; a committed manifest pins the baseline; a
command diffs the current tree against it and shows where it differs. Gate A's own inputs (the
negative suite's mutants) are pinned the same way. The internal invariants run on the corpus.
No output of nuni changes in E1 except the bug fixes it states (architecture: E1, D21,
Constraints).

## Scope
- Builds: the snapshot recorder (`nuni_suite::snapshot`), its inputs and manifest, the
  `nuni_parity self-snapshot record|check` command, the mutant manifest checked by `negative check`,
  the `gate` build profile, committed planted changes with their check script, black-box tests
  for five re-plants, and `nuni_suite` running recheck and the I8/I12 comparison on conformance
  and the bank.
- Not: any change to nuni's output except the bug fixes E1 states, the frontend crates' code
  (beyond the `dump cst` move, visibility a test needs, and those fixes),
  the header format (M7 owns `expect-diagnostic`), the graph diagnostics (E7).

## Current state
- `observe()` (`crates/nuni_parity/tests/determinism.rs:17`) renders every root module's verdict,
  diagnostics (`{:?}` of kind, phase, span, labels, plus code and message), top-level types
  (`nuni_suite::extract::module_types`) and resolution digests, and compares six thread and seed
  configurations inside one build. Nothing compares one commit with another.
- `dump types --expressions` (`crates/nuni/src/main.rs:259-297`) prints each expression's type
  separately through `display_type`, capped at 100,000 nodes per type.
- The negative suite regenerates its 3,300 mutants on every run from `(operator, seed, count)` in
  `parity/negative.toml` through `nuni_suite::mutate` (`SplitMix64` in `nuni_base::rng`, CST walks
  through `SyntaxTree::children`). `next_u64`'s sequence is pinned, and `mutant_hashes.rs` pins
  the first 50 mutants of each spec line by (member key, module path, bytes).
- The fuzz corpora under `fuzz/corpus/` are git-ignored and grow with every fuzz run.
- Six re-plants name tests behind internal APIs: M5-CP2-R1-B1, M5-CP3-F1 and M5-CP3-F1-bit
  (`nuni_types --lib`), M5-CP2-R1-N4 and M5-CP4-R1-B1 (`nuni_syntax --test views`), M4-CP3-R1-B3
  (`nuni_recheck`). `tests/replant/check.sh` runs each in a worktree.
- The crate-graph test (`crates/nuni_parity/tests/crate_graph.rs:21`) allows `nuni_suite` only
  base, syntax, ir and driver. Gates run in release, so the frontend's 19 `debug_assert!`s run only
  in debug unit tests and fuzzing.

## Design
### The recorder (`nuni_suite::snapshot`)
- `record(project, &Options) -> Vec<Entry>` checks a project with `Retain::TypedIr` and turns each
  root module's result into entries; it also checks with `Retain::InterfacesOnly` and fails (a
  recorder error, not an entry) unless verdicts and diagnostics are identical.
- Every listed module's verdict (with its shadowing package) and diagnostics are recorded,
  dependencies included, as the CLI prints them; the other entries are the root modules'.
- An `Entry` is `(module, key, value)` as plain text, the module as `package/Module`. Keys use names the format owns, never Rust
  enum names or ID numbers: `verdict`, `diag <kind> <phase> <code> <start>-<end>`, `type <def>` (the
  top-level type, aliases kept and expanded), `expr <start>-<end> <kind>` (one per HIR expression,
  `kind` a fixed table of names), `resolve <def>` (the resolution digest `observe()` renders), `cst` (a digest of the CST dump, the one `dump cst` prints, moved from the
  binary into `nuni_syntax` so both call it, output unchanged; with each token's kind and byte
  range). Entries with equal keys form a multiset.
- A type value is a bounded rendering (60 nodes, 400 bytes, as messages are bounded) plus a
  structural digest: constructors by full name (`author/project.Module.Name`), fields in name
  order, variables numbered per entry by first occurrence. Digests of variable-free nodes are
  memoized (context-free, so the cost stays linear in distinct types); nodes with variables are
  walked without recursion under a node cap, and a capped value says so. A diagnostic value is
  its message, labels and the Elm line:col the CLI prints.
- The format has a version string. From E1 on, a commit changes the recorder's format or classes,
  or the frontend's behaviour, never both (D21).

### Inputs and the manifest
- Input sets, each a list of projects: the corpus and the stripped corpus (members as the corpus
  check loads them), the negative suite (as `negative check` builds it), conformance, the bank, a
  frozen copy of the `analyze_no_panic` and `parse_roundtrip_wellformed` corpora (copied under
  `$NUNI_CACHE/snapshot/fuzz/<list hash>/`, never changed once written: the first `record`
  freezes it from `fuzz/corpus/` staged then renamed, and new finds join only by
  `record --refreeze-fuzz`, which writes a new directory; the manifest names the hash; a
  `parse_roundtrip_wellformed` input without its flag byte is skipped, every `analyze_no_panic`
  input, empty included, is a project; each input checked
  as a one-module project over `tests/prelude`: `analyze_no_panic` inputs are raw source loaded
  as applications; a `parse_roundtrip_wellformed` input's first byte is stripped and selects the
  project kind as the target's parse options do: application, package or kernel package), and the adversarial set: a small generator in
  `nuni_suite` (not the perf scripts), whose test asserts each workload's baseline entries hold
  the expected `Limit` (code and phase; the builder's cut gives no `Limit` until E3, so its
  workload asserts today's `Error` type, and E3 changes that as a stated change), making each limit's workload just past it: nesting 513, a
  type 10,001 levels deep, the builder's 1,000, the work budget (recheck's depth is the suite-run
  recheck test's: `check` does not run recheck).
- `parity/snapshot.toml` (committed): recorder version, baseline commit (the commit whose tree
  was recorded: the manifest commit's parent, whose recorder has the manifest's version), and one digest per (input
  set, project) over its sorted entries, and one hash over the frozen fuzz list. The frozen fuzz
  copy (an input, not rebuildable) lives under `$NUNI_CACHE/snapshot/fuzz/`; stored entries and
  per-module digests are rebuildable from the baseline commit, so they live in the main
  worktree's `target/self-snapshot/<baseline>/` (found by `git rev-parse --git-common-dir`, not
  the cwd or `CARGO_TARGET_DIR`, so worktrees share it), and `record` keeps only the current and previous baselines
  there (nothing under `~/.cache/nuni` is deleted). Decision rule: time `record` on 500 fuzz inputs
  first; if the full fuzz sets would take over 30 minutes at `--jobs 4`, or their per-project
  lines would put the manifest over 4 MB (one digest per fuzz set instead), minimize them
  (`cargo fuzz cmin` on a copy) before freezing. The full entries of conformance, the bank, the
  negative suite and the adversarial set are stored (below), subject to the size rule; the
  corpus, stripped corpus and fuzz sets keep digests only if the size rule below says so.
- Size rule, per set: before the format is fixed, record noredink-ui, the negative suite and the
  type-depth workload and measure bytes and peak RSS. A set whose full entries would pass 1 GiB is
  kept as digests, and a mismatch is shown by regenerating that module's entries from the baseline commit
  in a worktree; drill-down refuses a baseline whose recorder version differs from the manifest's.
- `nuni_parity self-snapshot record` refuses a dirty tree, records HEAD as the baseline, and writes
  the manifest and the stored entries (a re-record: a commit
  of its own naming the stated change), staged then renamed. `nuni_parity self-snapshot check [--set S]` records the current
  tree and lists every (set, project, module) whose digest differs, comparing key sets both ways
  (a missing or extra project or module is a difference), with the first differing entries. Exit
  0 clean, 1 differences, 2 cannot judge (a missing input, a fuzz hash or recorder version
  mismatch, a recorder error, a failed `InterfacesOnly` comparison). It never skips. A missing store never changes the verdict, which comes
  from the committed per-(set, project) digests; module-level listing then needs the store, and
  `check` says to rebuild it with `self-snapshot record --baseline-only`. That command, like
  drill-down, creates a worktree at the manifest's baseline and runs that commit's own
  `self-snapshot record --baseline-only [--set S]`; a store is published only once every (set,
  project) digest it holds matches the manifest. The store's layout is part of the recorder format
  (a change bumps the version).
- Adding an input (a new conformance test, say) is re-recorded in a commit of its own, with no
  behaviour change stated.
- Building the negative set verifies `parity/mutants.toml` (exit 2 on a mismatch), and a cargo
  test checks the manifest against the generator without judging. It runs under the memory cap with `--jobs`.

### The mutant manifest
`parity/mutants.toml` (committed): one SHA-256 per (operator, seed, index) over the mutant's
member key, module path and bytes; it replaces `mutant_hashes.rs`. It pins `parity/negative.toml` only: `negative check` with the default spec verifies every
generated mutant against it before judging (key sets both ways; an index whose generator now
fails is a mismatch), and stops at the first mismatch, an unlisted triple
or a missing manifest; `--spec` runs (the mutation fuzzing at closes, fresh seeds) skip it, and
the scratch-repository test passes an explicit `--spec`; `negative check --record-mutants` rewrites it (a stated change). A test pins
`SplitMix64::below`'s outputs beside `next_u64`'s.

### Gate profile and planted changes
- `[profile.gate]` inherits `release` with `debug-assertions` and `overflow-checks` on. The corpus
  and negative checks run under it at every E close. Decision rule: if it costs at most 3x the
  release time, `self-snapshot check` runs under it too; otherwise that runs in release.
- A real frontend bug found by E1's new oracles (the gate profile, the suite runs) is fixed in E1,
  in a commit of its own followed by a re-record, as a stated change.
- `tests/snapshot/plants/*.patch`: one planted change per class (a message, an inner expression
  type, an alias-preserving type, a `Limit`'s place, a verdict, a recovery tree's shape), each
  headed with the input set it must show up in. `tests/snapshot/check-plants.sh` applies each in a
  worktree (as `tests/replant/check.sh` does) and requires exit 0 on the clean tree, then exit 1
  with a difference in the plant's headed set; the plants' headed sets include both a stored and a
  digest-only set.
- A scratch-repository CLI test (as `negative_check.rs`) pins `self-snapshot record|check`'s exits
  0, 1 and 2 and summary lines on a tiny manifest (a missing project, an extra one, a wrong fuzz
  hash, a wrong version), and `negative check`'s stop on a missing or mismatched `mutants.toml`.
- `nuni_parity`'s usage text and `README.md` name the new commands, `[profile.gate]` and
  `check-plants.sh`.

### Black-box re-plants and suite-run oracles
- Five re-plants (all but M4-CP3-R1-B3) get tests through `nuni_driver::check` on source text, in
  `nuni_driver/tests` or as conformance tests; each patch's `test:` header points at the new test,
  and `check.sh` passes. M4-CP3-R1-B3 weakens recheck on a corrupted `TypedIr` that correct
  inference never produces, so it keeps its test against `nuni_recheck`'s public API, the
  trusted checker's contract. Decision rule: a re-plant with no source-level reproducer that
  fails with its patch (M5-CP3-F1-bit is the doubtful one: only the corpus caught it) keeps its
  internal test, with the reason in `tests/replant/README.md`.
- `nuni_suite` gains `nuni_recheck` as a dependency (crate-graph test updated) and a test that runs
  recheck (I7) and the six-configuration comparison (I8/I12) on every conformance test and bank
  program. The comparison compares recorder entries, replacing `observe()`; `determinism.rs`
  keeps only its corpus and mutant cases, on the same comparison. Under the 24-thread configuration,
  the corpus case asserts more than one worker in some phase (lesson M6; small projects start
  one).

## Data layout
None in the frontend. The recorder's entries are text.

## Invariants & verification
- The baseline commit equals `milestone-6` in output: at the baseline commit, the frontend
  crates' `src/` differ from `milestone-6` only by the `dump cst` move and visibility a test needs
  (a diff run on that commit); later fixes are their own commits, each with a re-record; `self-snapshot check` is clean at E1's head.
- `check-plants.sh`: every planted class is reported on its input set, on digests and stored
  entries alike.
- The recorder's own tests: keys and values stable under symbol renumbering (the seeded
  interner), multiset
  handling of equal keys, the `InterfacesOnly` comparison failing on a planted difference.
- The mutant manifest matches the current generator for all 3,300 mutants.
- Every re-plant fails its (new) test; the suite-run recheck and I8/I12 test passes.

## Performance workloads
None added; E1's close runs `perf/scaling.sh` and the peak-RSS check, as every E close does. The recorder's time and size are measured once (the size rule) and logged.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| E1-D1 | The recorder in `nuni_suite`, the command and manifests in `nuni_parity` | all in the harness | The recorder reads only the driver's results; the inputs need the corpus and the oracle's mutant pipeline, which are the harness's | OPEN |
| E1-D2 | Type values as a bounded rendering plus a structural digest, variables numbered per entry, variable-free nodes memoized | full rendering; numbering per module (an earlier entry's change renumbers later ones); per type with a full memo (collides) | Full rendering is expressions × type size (gigabytes on the depth workload; lessons M1, M5) | OPEN |
| E1-D4 | Stored entries in `target/`, the frozen fuzz copy in `$NUNI_CACHE` | all in the cache | Entries are rebuildable from the baseline commit; the cache's never-delete rule would let baselines pile up | OPEN |
| E1-D3 | The adversarial set generated by `nuni_suite` code | the perf Python scripts | Deterministic, versioned with the recorder, small | OPEN |

## Risks & mitigations
- **Recording the corpus takes too long for every change.** `self-snapshot check --set` lets a commit
  check the sets its change can reach; every E close runs all sets.
- **The recorder misses a class.** The planted changes, re-run at E8 after the gate code moves.
- **An equal-key multiset hides a swap.** Entries carry their value; a swap of two values under one
  key changes the multiset unless the values are equal, in which case nothing observable changed.

## Checkpoints
1. **The recorder.** `nuni_suite::snapshot`: entries, keys, type digests, the retention comparison,
   the format version; unit tests on small projects (stable under seeds, multisets, a planted
   retention difference). Accept: recording conformance twice gives identical entries.
2. **Inputs, manifest and command.** The input sets (the fuzz copy, the adversarial generator), the
   size measurement and its rule applied, `parity/snapshot.toml`, `self-snapshot record|check`. Accept:
   the manifest recorded at the checkpoint's head; `self-snapshot check` clean.
3. **The mutant manifest.** `parity/mutants.toml`, the check in `negative check`, `below` pinned.
   Accept: `negative check` passes with the manifest matched; a planted change to `mutate` stops it.
4. **Gate profile and planted changes.** `[profile.gate]`, its cost measured and the rule applied;
   the six planted patches and `check-plants.sh`. Accept: every plant reported.
5. **Black-box re-plants and suite oracles.** The five new tests, re-pointed patches, recheck and
   I8/I12 in `nuni_suite`, the crate-graph test. Accept: `check.sh` passes all 17; the new suite
   test passes; the full gate green.

## Amendments
- CP5: four re-plants move to black-box tests (`nuni_suite/tests/regressions.rs`), not five:
  M5-CP2-R1-N4 changes only a node's `ERRORED` flag, which no output shows (its patch left the
  new test passing), so it keeps its views test by the plan's decision rule, as M4-CP3-R1-B3
  keeps recheck's (`tests/replant/README.md`).
- CP4: the recorder records each root module's interface (`iface value|union|ctor|alias|binop`):
  the alias-type plant showed nuni keeps aliases only there (inference expands them), so without
  it no output carried an alias-preserving type. Format `nuni-snapshot 2`, re-recorded.
- CP1: dependencies' diagnostics and a root module's shadowing are recorded (the plan said root
  modules only; the CLI prints both). The type digest walks at most 10,000 distinct nodes per
  entry, then records `#capped`.

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES): 14 blockers, 9 distinct, all fixed: the mutant manifest's scope (default spec only) and key (member, path, bytes; replaces `mutant_hashes.rs`); the fuzz flag byte; M4-CP3-R1-B3 keeps its recheck-API test; the baseline is the recorded commit; the type digest (ground memo, per-entry numbering, full names, name-ordered fields); resolution and token entries, the suite's I8/I12 on recorder entries; no vacuous pass (exit 2, both-way keys, plants need a clean tree); each adversarial workload asserted to reach its `Limit`; size rule per set, entries in `target/`. D1 (baseline pruning) decided as E1-D4, not asked: no cache deletion needed. Cut: FNV and the memo's layout.
- Round 2: all fixes confirmed; 6 new problems fixed (the store's location and a missing store; E1-D2 matching the Design; E1's stated bug fixes in Goal, Scope and the baseline check; the builder workload asserting today's `Error`; the fuzz hash and manifest size; the worker-count bar).
- Closing check (DRY-RUN): 4 blockers fixed (the frozen fuzz copy keyed by its hash and never changed; the store's layout versioned, rebuilt only by the baseline's own binary and verified before publishing; a CLI test pinning exits 0/1/2 and the mutant stop; empty `analyze_no_panic` inputs kept); entries keyed `package/Module`; added inputs re-recorded alone; docs named.
- blueprint final
