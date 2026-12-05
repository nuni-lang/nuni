# Cleanup log

## milestone mode — milestone 1 (no previous tag: whole codebase)

### Baseline (4538af5)
Lines of Rust per crate (src + tests): nuni 366, nuni_base 1139, nuni_driver 422,
nuni_elm_project 361, nuni_ir 504, nuni_parity 4952, nuni_recheck 36, nuni_sema 1498,
nuni_syntax 1725 — total 10,999.
Dependencies: frontend crates use workspace crates only; nuni_parity has 12 (6 workspace,
serde, serde_json, ureq, flate2, sha2, plus nuni_elm_project).
Warnings: 0 compiler, 0 clippy (`-D warnings`). Strict lints (`unused_crate_dependencies`,
`unreachable_pub`, `unused_qualifications`, `unused_lifetimes`, `dead_code`): 1 unused
dependency (nuni_parity → nuni_recheck), 5 unnecessary qualifications.
Benchmarks: none recorded yet (no docs/perf-log.md); M1 has no gated workloads.

### Changes
- delete: `Tokens::comments` removed (only written; grep over all targets shows no reader; `LineIndex` reads `cr_ranges`). `LineIndex`'s field and docs renamed to `cr_ranges` to say what it holds.
- delete: dependency edges `nuni`→`nuni_sema` and `nuni_parity`→`nuni_recheck` (no path use; `unused_crate_dependencies` and grep), and `nuni_driver`'s dev-dependency on `nuni_ir` (duplicate of a normal one). M4 re-adds the recheck edge when the harness uses it.
- delete: `LineIndex::line_count` and `TokenKind::is_trivia` (no callers in any target); `NType::renormalize`/`to_raw` moved into normtype's test module, their only user.
- dedup: `nuni_base::on_big_stack`/`STACK_SIZE` replace four copies (driver, harness, sema tests, syntax tests) and two constants; `nuni_base::rng::SplitMix64` replaces three SplitMix copies and the two LCGs in the harness byte-flip tests. The interner's and normtype's sequences are unchanged (same algorithm); the byte-flip tests now try different 500 mutants, which is fine for a no-panic test.
- dedup: `NameSyms::remap` replaces the phase-2 rewrite copied in the driver and the sema tests; the `NO_QUALIFIER` encoding now stays inside `nuni_syntax`.
- dedup: `nuni_parity::user_elm_home` replaces two `$ELM_HOME`/`~/.elm` lookups; `nuni_parity::testing::{oracle_or_skip, m1_fixtures}` replace copies of the plan's skip policy and of the fixture lister in three test files.
- dedup: `nuni_base::line_index::advance_elm_col` is the single Elm column rule; the lexer (incrementally, keeping its cursor: the 100,000-token single-line invariant test still runs in 0.17 s) and `LineIndex::elm_position` both call it, so layout columns and reported positions cannot drift.
- dedup: `RecordPhase` (a variant-for-variant mirror of `nuni_base::Phase`) and its `From` impl are gone; records hold `Option<Phase>` through a small serde adapter over `Phase::as_str`/`parse`. Wire format unchanged; `phases_are_a_closed_set` still rejects `"Syntax"`.
- dedup: canonicalization lowers definition and lambda parameters and bodies through one `function(id, delayed)`. The pattern test was written four times, and the two sites chose the body and its error span differently. Only the unreachable empty-body error span changes, from (0,0) to the node's span.
- dedup: inference types definitions and lambdas through one `function_type`; `expect` poisons both sides once after reporting instead of in each of three arms.
- flatten: `canon::Canon` (the same four fields as `ModuleInput`, copied by `analyze`) is removed; `canonicalize` takes `&ModuleInput`, so the architecture's later `ModuleInput` fields reach it without another copy.
- simplify: `nuni_elm_project::load_with_paths` returns each module's relative path. `run` no longer reads and parses `elm.json` a second time, nor rebuilds paths by probing source directories with a silent fallback. Paths keep the `src/A/B.elm` form, so oracle cache keys are unchanged.
- test (before restructuring): `a_header_naming_another_module_is_a_syntax_error_at_the_name` pins the MODULE_NAME_MISMATCH span; passes on the old code.
- simplify: the driver's `Slot.tree` is owned outright, no longer an always-`Some` `Option` unwrapped later. `header_name` returns a real `Span` in the module's file instead of a placeholder `FileId(0)` that the caller rebuilt. The parser's unsupported-keyword set is matched once for both the code and the message (same commit).
- polish: seven unnecessary path qualifications removed (`size_of` is in the prelude, imported names); `conformance.rs` now has its code first and one test module last (the runner and spec coverage had been appended after a test module), and its module doc says it covers all three.
- recorded, not done (direction question, see below): `nuni dump` takes the module name from the first text line starting `module `, while the driver reads the CST header.

### Deferred to full pass
- None beyond the direction question.

### Direction questions
- D1: `nuni dump` should read the module name the way the driver does (from the CST header) instead of scanning text lines; a block-comment line starting with `module X` gives a spurious Syntax rejection in `dump` today. Doing so needs a small driver API addition (a "name the module from its header" option or an exported `header_name`). Recommendation: revisit with single-file and project loading in M3. **User decision (2026-11-23): do it in M3.**
- review fix (B1): `#[serde(default, with = "phase_name")]` restores reading a record without a `phase` key as `None`, which the adapter had silently turned into an error; pinned by a test that fails without `default`. The harness's re-export of `on_big_stack` is dropped: every caller names `nuni_base::on_big_stack`, as the conventions say.

### Result
After (HEAD): lines per crate nuni 366, nuni_base 1210, nuni_driver 420, nuni_elm_project 373, nuni_ir 504, nuni_parity 4908, nuni_recheck 36, nuni_sema 1444, nuni_syntax 1688 — total 10949 (from 10,999; the new tests and the
shared helpers are included). Warnings: 0 compiler, 0 clippy, 0 strict lints (was 1 unused
dependency + 5 unnecessary qualifications). Dependency edges: 3 fewer.
Full gate: 115 tests pass, 0 fail, with `NUNI_REQUIRE_ORACLE=1`; no fuzz targets exist yet
(M2 adds cargo-fuzz). Review: one blocker found and fixed (above).

## milestone mode — milestone 2 (scope: `git diff milestone-1..HEAD`, plus what it made dead)

### Baseline (32b7593)
Full suite green with the oracle (35 test binaries), conformance 101/101, `corpus check` and
`negative check` 100%, clippy `-D warnings` clean. Rust files changed since milestone-1: 40,
15,865 lines (the largest: lex/mod.rs 1,178 — unicode_tables.rs 1,800 is generated —
corpus/mod.rs 1,051, oracle.rs 1,035, canon.rs 621, parse/mod.rs 580, expr.rs 577,
run.rs 575, negative.rs 566). Cargo.lock: 811 lines. Strict lints (`unused_crate_dependencies`,
`unreachable_pub`, `unused_qualifications`, `unused_lifetimes`): 7 unnecessary qualifications
(6 in syntax tests, 1 in corpus/mod.rs), 3 unreachable `pub` items (the generated
unicode_tables.rs), no unused dependency. Benchmarks: docs/perf-log.md (M2 CP5–CP8).
- polish: seven unnecessary path qualifications removed (`unused_qualifications`).
- delete: `Constraint::exactly`, `SyntaxKind::is_expr` (no caller in any target, grep over crates/ and fuzz/), two re-sorts of the already sorted `module_paths`, and `Meta::elm_json`'s copy of `elm_json_bytes`'s path and URL.
- delete: the `LINE_START` bit of `sig_col` and the lexer's `seen_sig_on_line` bookkeeping (no reader since M2-D8; both lexers changed together, I4 holds on the corpus). `bench parse` 1.196 s against 1.189 s at a higher load: unchanged.
- delete: the 60-line hand-written GLSL scanner (written at CP1, before the lexer). `uses_glsl` now asks the lexer for a `Glsl` token over the package's module paths. Checked: each of the 8 GLSL-excluded members still has GLSL modules, and `corpus_lex` now asserts that no included module lexes a `Glsl` token.
- dedup: `run::Tally` (absorb a case, list `MISMATCH`/`NOT COMPARED`, exit code) and `run::exit_code` replace three copies of the exit rule and two hand-folded summaries in `corpus check` and `negative check`. The sanity rule (`Sanity`) and `negative check`'s exit code are pure and unit-tested (review-log CP6 N4, CP8 N4: the exit-2 branches can now fail a test). Within one source of `negative check`, a listing that mixes mismatches and not-comparable cases is now grouped by kind instead of by case; no pinned output changes, and both real runs print byte-identical output.
- dedup: `corpus::parse_options_of` (four copies of "the member's `elm.json` name, else `app`, then `parse_options`") and `testing::corpus_members_or_skip` (two copies of the corpus skip policy).
- dedup: `corpus_here()` and `env_hooks()` in the CLI (four `Corpus` constructions, two hook readers).
- dedup: `conformance::TEST_ELM_JSON` and `TEST_APP_DEPENDENCIES` (three copies of the test application's `elm.json`, one hard-coded dependency list).
- dedup: every persistent harness write stages with `oracle::stage_path` (one counter instead of four) and publishes with `oracle::rename_into`; `write_records` uses `write_atomic`; `git_fetch` and the elm-format extraction no longer use a fixed `.stage` name. `runnable_binary` and `entry` replace three copies of the binary-and-`unshare` preamble and two of the cache-entry path; `run_in_place` is `timed_in_place` with the shared home. `module_paths` reads source directories through `oracle::source_dirs_of` (one rule and one escape check). `corpus check` and `negative check` print the same as before.
- flatten: `run_staged` and `build_one` take the `Manifest` instead of three values derived from it (the `too_many_arguments` allow is gone).
- flatten: canon looks each annotation up where it lowers it (the `(definition, annotation)` staging list and `value_decl`'s forwarding were leftovers from pairing); the two identical expose-everything loops are one.
- simplify: `Parser::repeat` (the no-progress loop guard, written six times), `Parser::definition` (the name-params-`=`-body tail shared by `value_decl` and `let_def`), and `eat` at ten sites that spelled it out. `bench parse` 1.188 s (unchanged). Kept separate on purpose: the `(op)` rule in exposing lists (byte adjacency) and in expressions (Elm's position test after `(`), two Elm sites.
- polish: seven unnecessary path qualifications; stale docs (the parser's layout paragraph and expression bullet, canon's "pairs annotations", the corpus step list, a doubled doc line).
- not done (milestone 3, D1): one module-name reader for the driver, `negative check` and `dump` (O15).
- review (simplicity-auditor, REVIEW): three blockers, fixed in 2733ed4. `negative check` fails once, early, on a missing registry snapshot again (the manifest refactor had moved the call into every build). `oracle::stage_then_publish` removes a failed stage: `git_fetch` and the elm-format extraction had lost their cleanup when they moved off a fixed `.stage` name, and `extract_zip` now uses the helper too. Canon's exposing is three guard clauses over one `expose_all` again (the nested-`Option` match read worse). Notes also fixed: `run_in_place` checks the binary first again; `corpus check` loads only built members; `TEST_ELM_JSON` is imported plainly; a long doc line is wrapped.

### After
Rust files changed since milestone-1: 15742 lines (baseline 15,865). Strict lints: only the 3
`unreachable_pub` items in the generated unicode_tables.rs. No dependency added or removed.
`bench parse` 1.188 s (baseline 1.189 s). Full gate: 35 test binaries green with the oracle,
conformance 101/101, `corpus check` 13,988/13,988, `negative check` byte-identical output
(0 mismatches), fuzz short budgets clean (lex_roundtrip 30 s, lex_simd_vs_scalar 30 s,
parse_roundtrip_wellformed 60 s). Conventions updated (`ast` views, `Parser::repeat`,
`stage_path`/`rename_into`, `Tally`, `corpus_members_or_skip`).

## milestone mode — milestone 3 (scope: `git diff milestone-2..HEAD`)

### Baseline (7f2b720)
Rust files changed since milestone-2: 18,398 lines (the largest: lex/mod.rs 1,214,
corpus/mod.rs 1,022, nuni_ir 981, run.rs 950, canon/expr.rs 850, negative.rs 796, infer.rs
765, elmbin.rs 765, canon/decls.rs 764, driver 745, canon/mod.rs 731). Strict lints: 17
unreachable `pub` items (`pub fn` on crate-private types in canon/env.rs, types.rs,
driver/imports.rs), 3 unnecessary qualifications (sema/lib.rs), and the 3 generated
unicode_tables.rs items. Full gate green at b8331b0 (41 binaries, corpus and negative checks
0 mismatches). Benchmarks: docs/perf-log.md (M3 CP8).
- delete: `nuni_elm_project::load` and `load_with_paths`, `TypeTable::frozen` (no caller in any target since M3; loaders use `load_with`, interface tables `from_distinct` + `freeze`).
- dedup: exposing entries are `env::Exposed` (canon's `Entry` mirrored it variant for variant and was converted per import).
- dedup: `own_token`, `record_ext` and `field_name` on a non-allocating reverse walk that `own_tokens` also uses (nine sites collected a vector to find one token; the child-skipping rule is written once). Break test: conformance fails when the walk stops skipping children. S5 record 8x 19.0 → 18.9 ms, W1 8x 78.7 → 78.0, S5 chain 8x 205.0 → 204.2 against the CP8 build: unchanged.
- dedup: `Tally::merge` and `Tally::exit_code_with` (negative check merged five fields by hand and restated the exit rule's composition).
- dedup: `Expect::record` (the expectation table was in run.rs and conformance.rs, both grown by M3's three variants).
- dedup: one `analyze_src` setup for sema's tests (three copies of 25 lines).
- dedup: the elm-format cases are named by `nuni_driver::parse_file` (M2's deferred O15: a third module-name reader). Same names on the pinned cases and on all 170 staged files.
- flatten: `compare_project` takes the dependency targets (every caller passed `Some`); `Foreign::new()` holds the built-in `List` (one caller passed `Some(LIST)`; the scope was built twice).
- simplify: mutants carry their stratum (`path_op` reparsed it from the ID; `negative check` output unchanged); `ctors_seen` a `HashSet`, the incoming-port message one const, `op_at` and `LetNodes` inlined, the ports' poison type a plain `if`.
- polish: `Case::stratum_hit` (was `syntax_rejected` since CP7), stale milestone notes (canon's module doc, CLI help, `DEPENDENCY_CEILING`, robustness reasons, a misplaced comment), 17 `pub fn` on crate-private types made `pub(crate)`.
- rejected: making the test wrapper `run::compare` take `unjudged` (O9): ten test calls would pass an empty set for nothing.
- direction question (D1, plan interface): `ProjectResult::interfaces` holds `(ModuleName, Arc<Interface>)` while `Interface::canonical` holds the same name. Recommendation: `Vec<Arc<Interface>>`, with the plan amended; left as specified.
- review (simplicity-auditor, REVIEW): one blocker, an orphaned `path_op` doc line on `Sanity`, fixed with its notes (`own_tokens_rev`'s impossible branch, `Foreign` without a `Default` that lacks `List`, `ExposedAt`).

### After
Rust files changed since milestone-2: 18275 lines (baseline 18,398). Strict lints: only the 3
generated unicode_tables.rs items. No dependency added or removed. Benchmarks unchanged
against the CP8 build (S5 record and chain 8x, W1 8x). Full gate: 41 test binaries green
with the oracle, conformance 176/176, spec coverage 0 problems, `corpus check` 13,934 match
(through Names 13,931, 3 unjudged), `negative check` 0 mismatches, fuzz 60 s per target
clean (4 targets). Conventions: canonicalization's no-allocation helpers, `pub(crate)`
methods, no `Default` differing from `new`.

## milestone 4 (types and the typed IR)

### Baseline (0b3234d)
Rust files changed since milestone-3: 21,567 lines (the largest: infer.rs 2,929,
corpus/mod.rs 1,593, recheck 1,478, oracle.rs 1,220, nuni_ir 1,200, run.rs 1,129,
negative.rs 986, canon/expr.rs 817, canon/decls.rs 771, driver 758, canon/mod.rs 710,
sema/lib.rs 707). 19 workspace dependency entries. Strict lints: 9 unnecessary
qualifications (sema/lib.rs, recheck, corpus/mod.rs, driver schedule.rs and robustness test,
nuni main.rs), 2 unreachable `pub` in tests/locality, and the 3 generated unicode_tables.rs
items. Full gate green at adc5e2a (46 binaries, corpus and stripped checks 0 mismatches,
negative check 0 mismatches, conformance 278, fuzz clean). Benchmarks: docs/perf-log.md (M4
CP8).
- dedup: `over_budget` (the work-limit guard and message, four copies) and `class_params` (fresh variables classed by parameter name, three copies) in inference.
- dedup: `record_gen`, `gen_vars` and `freeze_gen` (a binder's generic variables recorded three times, read back four times and frozen into quantifiers three times, by hand).
- polish: stale comments after M4: the occurs check (cycles through links), `ctor_parts`'s doc glued onto `alias_ctor_parts`, M4 CP5 notes, `use_scheme`, recheck's 'not yet covered', `DEPENDENCY_CEILING`, `poison_free`'s reason (a trusted dependency's poison, not the ceiling), the negative suite's phase, a repeated `written_ext` line.
- dedup: recheck's `peel_params` (the arrow-per-parameter rule, three copies in lambda, `let_def` and `definition`). Break test added first (a parameter corrupted in each; the branch was untested): fails when the helper skips the check.
- dedup: recheck's `row` (the use's instantiation row, four hand slices), `param_subst` (a declaration's named parameters by the row, three copies) and `union_con` (two copies). Break test: corruption tests fail when the substitution is empty. Left: `ctor_pattern`'s class check (it returns a message, not a failure), the local/global instantiation blocks (two copies with their own messages).
- dedup: `run::close_over_refs` (the transitive "refers to" fixpoint over `Facts::refs`, in the recursive-group rule and `judge_instances`: same type, same meaning). Found on the way, pre-existing, not cleanup: the debug build of `elmo::tests::nesting_up_to_the_limit_decodes_and_beyond_it_is_an_error` overflows its test thread's stack (the gate runs release); for the hardening pass.
- dedup: `ledger::type_line_def` (the rule and `annotation_instances` each recognized `M.d: oracle Some(…)` lines); the annotation check reads nuni's type from the report's records instead of unquoting it from the line's Debug text. Verified by the gate's stripped check (same counts).
- dedup: `nuni_side::expr_children` (the I9 test's `referrers` copied the digests' walk arm for arm: a new child missed in the test would silently shrink I9's referrer sets). Recheck's `Tree::new` keeps its own (parent links; I7 independence).
- dedup: `Variant::ALL` and `Variant::parse` (main.rs's `crate_variant` restated `Variant::name` inverted, and the check's hint wrote two names inline); round-trip test.
- flatten: `compare_project_gates` is `compare_project` (the gate-on wrapper had one caller); its doc's stale 'the corpus before its typed builds' now names the real gate-off user, the negative suite.
- flatten: `nuni_side::to_raw` private without its depth parameter, `RAW_NODE_LIMIT` private (one caller, always 0; no user outside the file).
- rejected: folding `run_staged`, `cached` and the test-only `read_project` into their `_only` forms (O11): eight common calls would pass `None`; the short forms read the common case plainly.
- simplify: `facts`' `let mut rec = rec`, `check`'s recomputed type-error flag, recheck's `unalias` before `view` (which unaliases), `effect_checks`' `flexible` closure's unused `&Self`.
- simplify: three hand-sliced quantifier ranges use `Range::as_usize`; the stripped check's annotation totals are four counts (the failed and unjudged lines were cloned into an `Instances` only to be counted).
- left: `untyped`'s explicit `Scheme { quant: Range::default(), ty: error }` (as clear as `..Default::default()`).
- polish: the 9 unnecessary qualifications; `tests/locality`'s `Config` and `run` `pub(crate)` and its `#![allow(dead_code)]` dropped (both test binaries use every item). Strict lints: only the 3 generated unicode_tables.rs items.
- review (simplicity-auditor, REVIEW): CLEAN; its notes done: `freeze_gen` loops over the pool by index (the `gen_vars` copy allocated per frozen binder), infer.rs's module doc reflowed to 100 columns.
- direction question (D1, nuni_ir public API): a `Hir::let_groups` iterator would replace the `group_end` split written in infer.rs, recheck and run.rs's `facts`, but recheck would then decode `let` groups with code inference also uses (I7 independence; `sccs()` is the precedent). Left as is; for the owner. **Decided (2026-11-28, M5 after CP2; owner: no duplicated logic):** `Hir::let_groups` added and the three copies removed. The shared code decodes the HIR's layout (`group_end`), not anything inference concludes, as `sccs()` does, so I7 keeps its independence. No test covered the split (all three passed with one group per `let`); `types/let-group-order.elm` now does (it fails then, and matches the oracle).
- deferred to full pass: the three test project builders in nuni_driver/tests (O15); `ctor_pattern`'s inline class check and the local/global instantiation blocks in recheck (two copies, own messages).

### After
Rust files changed since milestone-3: 21,541 lines (baseline 21,567; the cleanup range is
378 insertions, 404 deletions, including 3 new tests). Strict lints: only the 3 generated
unicode_tables.rs items (baseline also 9 unnecessary qualifications and 2 unreachable `pub`).
No dependency added or removed. Benchmarks, A/B against 0b3234d under the same load (20 runs):
s5-chain 8x 543.6 → 546.9 ms (+0.6%), W3 16000 205.1 → 208.5 (+1.7%), rec-imported-poly 2x
1212.5 → 1207.3 (−0.4%): noise; the rest of the bench against CP8 within ±3% at higher load.
Full gate: 46 test binaries green in release with the oracle, conformance 278/278, spec
coverage 0 problems, `corpus check` and `corpus check --stripped` output byte-identical to
before the cleanup (13,927 and 10,916 match, 0 mismatches), `negative check` output
byte-identical (0 mismatches), fuzz 60 s per target clean (4 targets). Conventions: spines
from an explicit stack, ledger firings printed, recheck independent of inference, the shared
HIR walk.

## milestone 5 (exhaustiveness, `main`, recovery)

### Baseline (3902843)
Scope: `git diff milestone-4..HEAD` (70 Rust files, 25,599 lines; the split moved inference
into `nuni_types/src/infer/`, new: `patterns/` 1,200, `nuni_suite` `mutate.rs` 583 and
`bank/` 560, `nuni_canon/src/literal.rs`, `nuni_types/src/elm_compat.rs`, `nuni_parity`
`bank.rs`). Crates: nuni 1,019, nuni_base 1,455, nuni_canon 3,031, nuni_driver 2,322,
nuni_elm_project 819, nuni_ir 1,745, nuni_parity 13,263, nuni_recheck 1,903, nuni_suite 3,857,
nuni_syntax 6,633, nuni_types 5,678. 95 crates in Cargo.lock. Strict lints
(`unused_qualifications`, `unreachable_pub`, `unused_crate_dependencies`): 2 unnecessary
qualifications (nuni_types lib.rs), 13 unreachable `pub` in `nuni_types::patterns`, 6 in
`nuni_suite` json.rs, and the 3 generated unicode_tables.rs items. Full gate green at
3902843 (59 binaries in release; corpus, stripped, negative suite and conformance 0
mismatches; 16 re-plants caught). Benchmarks: docs/perf-log.md (M5 CP3).
- dedup: `mutate.rs`'s helpers (O1): `splice` and `token_bytes` (two copies each), `pick` (eight), `nodes_of` (three), `drop_entry` (three: exposing, fields, branches, the last the same rule); `SwapArgs` and `WrapList` are splices. Byte for byte: `mutant_hashes.rs` and `each_program_is_its_generators_output` hold.
- dedup: `TypeTable::unalias` (O2; five copies of the alias-following loop: `TypeBuilder::dealias`, inference's and recheck's `unalias`, two inline in the payload and `main` checks). Recheck reads the table's layout through it as it does through `view` (I7 unaffected, as with `Hir::let_groups`).
- dedup: one `claim` rule (O3; the first-owner-or-later step for types, constructors and values, three copies of a `Claim` match; the enum is gone) and one broken predicate (`in_flagged`; `|| errored()` was implied, every errored item's bytes being flagged). Found on the way, a fix in the same commit: the values' rule judged a first owner broken only when it was a definition, so a broken port followed by a clean port of the same name clashed; ports are values like definitions now (`a_broken_port_declared_first_does_not_clash_with_a_clean_one`, red on the old rule).
- dedup: `Hir::ctor_slots` (O4; inference's `ctor_of` and the patterns' `own` built the module's constructor-to-(union, tag) table twice).
- dedup: `Stratum::ALL`, `name` and `phases` (O5; each stratum's phases were written in the sanity match, the summary table with hand-made labels, and the docs); the summary lines derive from them, byte-identical (`negative_check.rs`'s exact-output test).
- simplify: `str::floor_char_boundary` (O7) for the two hand-written boundary loops in `display_type_within` (`a_bounded_display_cuts_names_on_character_boundaries` holds).
- dedup: `From` between `record::Region` and `header::Region` (O9; three hand conversions, and `run.rs` re-implemented the header's `l:c-el:ec` display); the first-error lines are unchanged (conformance output). One type with a serde remote for an `Option` field was more machinery than the two conversions; left.
- left: `Tally::first_error_differs` (O8): `first_errors` counts a rejection only when it carries a phase, the list every differing rejection, so deriving one from the other could change a printed count; `FirstErrors` is sized by `Phase::ALL`.
- simplify: core type names compared by `TyCon` constant (O10; `String`, `Int`, `Float`, `Bool`, `List`, `Cmd`, `Sub` were compared as strings beside the constants inference uses); `named` stays for names without one (`Json.Encode.Value`, `Maybe`, `Array`, `VirtualDom.Node`, `Platform.Program`).
- dedup (D1, with O11; by the owner's standing instruction, no duplicated logic, decided here as M4's D1 was): `nuni_types::check(hir, canon, input)` takes canonicalization's diagnostics, decides the no-`Limit` rule and returns them first; the driver, the fuzz target and the test helper had each repeated the five lines, and `TypesInput::canon_errors` is gone (architecture and plan amended; M5-D1 is OPEN). The imports' interface map is built once per `check` (it was four times), and inference borrows it; `patterns::Input::module` was `typed.hir.module`.
- dedup: `oracle::is_stage` (O12; `make` re-encoded `stage_path`'s naming to recognize a killed run's stage).
- dedup: the `types` generator's record arm used its `vars` (O13; it recomputed the same filter as `own`); the bank's programs are unchanged (`each_program_is_its_generators_output`).
- simplify: the driver's recovery parts (O14): the read modules are a `Read` struct (an anonymous six-tuple named in a comment), `finish` does a waiting module's bookkeeping once and branches only on what happens at zero, and the worker `match`es its `Job`. Robustness, recovery and determinism tests hold.
- simplify, and a stated behavior change: the Patterns check scans its groups (O6): each definition's and `let` definition's parameters, each destructuring, each lambda's parameters and each `case`, in the HIR's arrays; the `Task` stack, `drain` and `children` (a second per-`ExprKind` child list) are gone. The diagnostics are sorted after, so only which group a spent budget stops at can move. Verified by the gates (corpus, negative suite, conformance: an unreachable expression would add diagnostics).
- polish (O15): stale since the split or the new phases (nuni_types' module doc and `ModuleOutput`, "sema" in nuni_ir and nuni_base, the negative suite's milestone list, `Sanity`, `stratum_hit` and `negative_check` docs, "three strata" in the help and README), the fuzz target's long doc line, `NUNI_I9_DUMP` documented and read in one `dump`, `flag_items_at` lists the root's children directly; strict lints: the 2 qualifications and the 19 unreachable `pub` fixed (only the 3 generated unicode_tables.rs items remain).
- review (simplicity-auditor, REVIEW): B1 the scan's order shows where the budget runs out (the `Limit`'s span, and the Patterns errors listed before it, with an earlier error); verdicts and phases unchanged. The old dependency-ordered walk cannot be rebuilt from the flat arrays cheaply, and neither order is Elm's (Elm has no budget): kept as a stated behavior change, pinned by `a_spent_budget_is_a_limit_unless_an_earlier_error_decides` (two groups over budget: the `Limit` is at the first in source order). O1 two doc lines rewrapped; D1 the owner's instruction recorded, the plan's CP1 amendment marked superseded.
- deferred to full pass: none new (the auditor's O8, `first_error_differs`, is left with its reason above).

### After (c5a0a82)
The cleanup range (9a21e64..c5a0a82, 15 commits): 435 insertions, 498 deletions in crates/ and
fuzz/, including 3 new tests. Crates: nuni_canon 3,031 → 3,001, nuni_types 5,678 → 5,611,
nuni_ir 1,745 → 1,739, nuni_recheck 1,903 → 1,895, nuni_driver 2,322 → 2,333 (the `Read`
struct), nuni_suite 3,857 → 3,873 and nuni_parity 13,263 → 13,288 (named helpers, the tests),
the rest unchanged. Strict lints: only the 3 generated unicode_tables.rs items (baseline also
2 qualifications and 19 unreachable `pub`). No dependency added or removed. Two behavior
changes, each stated with a test: a broken port no longer clashes with a clean one (46ddfc2);
a spent Patterns budget stops at the first group in the HIR's order (bb05a2d). Hot code
touched (inference's interface map and constructor table, the Patterns scan): measured by the
guard's regression gate next. Full gate: 59 test binaries green in release; conformance 326
match the oracle; negative suite through Main 0 mismatches (first errors as Elm's unchanged);
corpus 13,927 and stripped 10,918 modules, 0 mismatches; fuzz 144 s, no new artifacts.
Conventions: per-message bounds, recheck's shared layout readers, the bank and `regress:`,
`stage_then_publish`.

## E1 the safety net (milestone mode, 2026-11-29)
Baseline: HEAD after CP5 (full suite, clippy, 17 re-plants, 6 plants, self-snapshot clean).
Scope: `git diff milestone-6..HEAD`: new `nuni_suite::{snapshot, adversarial, invariants}`
(672, 203, 94 lines), `nuni_parity::selfsnap` (1,106), the mutant manifest in
`corpus/negative.rs`, `nuni_syntax::dump` (moved from the binary), tests `regressions.rs`,
`invariants.rs`, `self_snapshot.rs`, `mutant_manifest.rs`, scripts `tests/snapshot/check-plants.sh`,
`tests/lib/patched-worktree.sh`. Warnings: 0 (clippy -D warnings, workspace). Benchmarks: none
touched (no hot frontend code changed; the dump move is the CLI's `dump`).
Hunt (simplicity-auditor, 12 opportunities, all taken):
- delete: `tests/snapshot.rs` (invariants.rs records the same cases under six configurations,
  the first with the same options); `prune_store`'s worktree/build clauses (only 40-hex names
  are deleted); determinism.rs's forwarding `differs`; an `Oracle` built only for its root.
- dedupe: the frozen fuzz copy resolved in `Ctx::inputs` only (four sites; its error reaches
  check's one cannot-judge path, and the baseline side no longer hashes ~88k files it does not
  read); `fuzz_files` (three loops); `Manifest::digests_of` (two filters); `run_baseline` and
  `Ctx::for_baseline` (the baseline protocol twice per side; arguments unchanged);
  `snapshot::first_difference` (record and the determinism check); one outcome comparison in
  `record` (a prefix filter re-derived it); `sorted_fields` (two sorts per record node).
- simplify: the store's per-set staging through `stage_path` (a failed set leaves nothing).
- polish: `manifest` for the internal steps' path (it was `into_store`); `configurations`
  private.

## E2 (seams), milestone mode — baseline (2026-11-30)
Commit 553f176. Scope: milestone-E1..553f176 (`nuni_driver`: lib, analyze, decide, pool, crawl,
schedule, session, listing; the CLI's check output; the recorder's listing; purity, pipeline,
session tests; the fuzz target). Driver source 2,365 lines (lib 867, session 262, imports 259, crawl 251, schedule 243, pool 146, decide 144, analyze 128, listing 65). clippy -D warnings clean.
- delete: analyze_module, ModuleJob, Faults, Analyzed crate-private (no outside caller; Session is the entry point); Session::analyze starts its own big stack (all four callers wrapped it); Workers::lock private (pool.rs is its only caller).
- dedupe: Module::analyze builds the job, runs analyze_module and conclude for phase 3 and the session (the Alone rule was written four times); ModuleJob, Faults and analyze_module private to analyze.rs; it takes the check's Options (retention, injected faults).
- dedupe: parse_source (tree, local table, line index) for parse_file, parse_one and the panic path; Module::panicked builds a panicked parse's record.
- flatten: the crawl builds its scope and roots (check's only use of them), threads read from Options (it travelled beside them and was clamped three times), the crawl's too_many_arguments allow gone; scope_inputs is the one builder of the scopes' inputs (the session computes it once in new).
- simplify: the session's cycle membership from the one reverse search it already needed (importer lists built once in Session::new; no per-call edge clone or Tarjan pass).
- simplify: phase 3's dependents hold only modules that wait for their imports (finish re-tested it per edge); the Alone list renamed extra to alone with its real contract.
- simplify: SessionOutput's deps replace the module's own interface or push it (was a resize filled with it).
- polish: check_on_this_thread (140 lines, three phases) reads as the pipeline; phase 2 is resolve(), the results outcomes().
- polish: the record, its constructors, settle and phase 1's parse move to module.rs; lib.rs is the public types and the pipeline.
- polish: the recorder computes the listing once (outcome_entries returns it for entries); Inject's docs name every phase it reaches.
- polish: pipeline.rs's helper returns the SessionOutput and the syntax diagnostics (the Output struct imitated the deleted helper).
- polish: parse_roundtrip_wellformed takes elm/core from the vendored prelude and requires it (it fell back silently to no dependencies without the corpus cache); the fuzz crate drops nuni_elm_project.
- Gate after the cleanup (ce6e1e5): full suite 67 binaries green; self-snapshot 0 differences.
  Driver source after: 2,411 lines (lib 585, module 333, imports 267, crawl 245, session 244,
  schedule 205, analyze 178, pool 146, decide 144, listing 65): the growth over the baseline is
  `Module::analyze`'s and the module split's docs; check_on_this_thread 140 lines to 45.
- For the owner: `analyze_module` and its job became crate-private, against the plan's "(pub)"
  (the cleanup review's B1; plan Amendments); a one-line revert if a public entry is wanted.

## E3 (vocabulary), milestone mode — baseline (2026-11-30)
Commit d299329. Scope: milestone-E2..d299329 (`nuni_base` graph, span, lib; `nuni_ir` split
into hir, types, typed, interface, display, and builder; the readers of spans and ranges in
canon, types, recheck, the suite, the harness and the CLI; the driver's cycles and limits
tests). In-scope files 15,057 lines (builder 418, hir 597, graph 156, span 99). clippy
-D warnings clean; full release suite 67 binaries green; self-snapshot 0 differences.
- simplify: the builder's depths fill forward over the table (a node follows its children), no
  stack or sentinel; linear once per builder (A/B at the guard).
- dedupe: one substitution lookup in the builder (`copy` searched twice, then `expect`ed).
- simplify: a cut port is a guard (`continue`), not an `Option<Result>` matched three ways;
  `check_port` reads the table it is given; canon's SCC callers use `cycles()` or `iter()`.
- polish: the suite's type extraction bounds depth by `MAX_TYPE_DEPTH` (a literal 10,000).
- flatten: recheck's `slice` forwarder inlined (ranges are typed).
- dedupe: one project builder in the limits tests (two built the same package).
- delete: `ByteRange::len`, `is_empty` (no caller; compiled without them; plan amended).
- kept: the driver's `cycles_need_no_recursion` (a test of code that still exists).

## E4 CP5: the lexer, line by line (2026-12-04)
`crates/nuni_syntax/src/lex/mod.rs`, every function read. Behaviour frozen: self-snapshot 0
differences, syntax tests green, `lex_roundtrip` fuzz 60 s (96,516 runs; seeded read-only from
the frozen `parse_roundtrip_wellformed` copy, as `lex_roundtrip` has none). Cost through `syntax`
(callgrind, CP4 build against CP5): w1-typical-8000 +0.26%, w2-longline-800000 -0.7%.
- dedupe: `op_kind` is the one list of operator characters and their tokens; `op_char` is a
  256-entry table built from it at compile time (`op_kind` called per byte cost +1.3% of
  lexing W1 in callgrind: `run` asks of nearly every byte).
- dedupe: `lower_start`, `upper_start`, `inner` share `class_width` (an ASCII class, else a
  decoded character's class); each is one line naming its classes.
- simplify: `operator_run` finds the run (`uncut`) by the scan and its cut by one search; the
  two punctuation lists are named for why they differ (`SPACED_WORDS`, a `--` after them is a
  comment; `PUNCTUATION_RUNS`, they carry no name).
- simplify: `intern_name` names the token just pushed (both callers computed the index).
- flatten: the `[glsl|` block is a method like every other multi-byte token, found by one
  `windows` search; `#[inline(never)]`, as inlined into `run` it cost W2 +2% (layout).
- polish: `run`'s tab run is a scan and its `glsl` arm a call; `number`'s exponent and sign
  checks are `matches!` on `get`.
- Review round 1 (reviewer's differential: 3.7M inputs, old and new lexers identical; mine
  after the round: 20,000 generated inputs, `dump tokens`/`dump cst` and diagnostics identical
  against d7c3a51; snapshot 0 differences; fuzz 60 s, 93,043 runs; callgrind through `syntax`
  against CP4: W1 +0.6%, W2 +0.7%):
  - dedupe: `lead_width` is the one UTF-8 lead-byte table (`char_width` and `decode` each had
    one); `stray_width`'s and `class_width`'s ASCII guards went with it (`decode` refuses
    non-lead bytes).
  - dedupe: `literal` is the one tail of a string, char or GLSL token (push, the `\r` range
    before the end column is measured, `significant`, the unclosed report), its order stated.
  - simplify: every byte run is a named scan pinned by `scan_tests` (`tabs_end`, `ops_end`,
    `digits_end`, `hex_end` added): `number`'s digit closure and hex loop, `escape`'s hex loop
    and the tab and operator runs; `find`'s doc corrected (`i..len`, no precondition), so
    `inner_end` lost its length guard; `upper` and `number` read bytes through `get`.
  - polish: `punct_kind` maps the one-byte punctuation (`run` matched each byte twice); the
    two punctuation lists say why `.` and `::` differ, and the `NameSyms` and `operator_run`
    docs link them instead of restating them.
- kept: `TokenKind` (`is_trivia`, `is_op_char`, `COUNT`), `NameSyms` (`remap`, `get`,
  `get_near`), `Tokens` (`len`, `is_empty`, `range`, `verify`), `keyword`, `char_width`,
  `stray_width`, `decode`, `find` and the five scans, `Lexer::inner_end`, `push`, `diag`,
  `elm_col`, `lines_in`, `significant`, `token`, `name`, `tab_diag` (four reports of one kind),
  `lower`, `block_comment` (its tab-run rule, which spans a nested `{-`, is the snapshot's),
  `lex`. Changed above: `run`, `operator_run`, `glsl`, `upper`, `number`, `escape`, `string`,
  `char_literal`, the width and class functions, `scan_tests`.

## E4 CP6: the parser, line by line (2026-12-04)
`crates/nuni_syntax/src/parse/`, every function read. Behaviour frozen, after the review
round: self-snapshot 0 differences; negative check 0 mismatches (3,300 mutant cases,
manifest matched); `dump cst` (tree, tokens, diagnostics, exit code) identical to CP5's on the
2,771 `.elm` files under `tests/` and 15,000 generated fragment strings (the reviewer's own
differential: 3,072 recovery-heavy files and 72 at the depth limit, identical);
`parse_roundtrip_wellformed` fuzz: the frozen copy's 33,577 inputs replayed, then 60 s of
mutation seeded with 300 of them (2,056 runs: the target checks elm/core through Names on each
input, about 30 ms). Cost through `syntax` (callgrind, CP5 against CP6): w1-typical-8000
+0.09%, s5-case-8x -0.06%, s5-record-8x +0.9%.

The grammar repeated its shapes; each is one combinator in `mod.rs`, and the grammar files
read as the grammar:
- dedupe: `nested` (a nesting level, or a `Missing` past it): `expr`, `pattern`, `tipe` and
  `param` each opened with it.
- dedupe: `comma_list`, `list` and `parenthesized`: the items, lists and paren/tuple endings
  of expressions, patterns and types.
- dedupe: `applied` (`Upper term*` or a term): `type_app` and `pattern_part` were one function.
- dedupe: `joined` (a flat node over `one (word one)*`): `tipe`'s arrows, `pattern`'s conses.
- dedupe: `record_fields` (`}` or `[base |] field, … }`): the expression record and the
  record type.
- dedupe: `aligned_block` (items aligned on the first, `withIndent`): `case` branches (now
  `case_branch`) and `let` definitions; `let_def` no longer sets `first_ok` itself.
- dedupe: `annotation` (`name : type`, if one starts here): the top-level and `let` copies.
- dedupe: recovery written once: `expect` and the new `expect_word` replace every "eat, else
  error and `Missing`" block (seven: the manager field type, import alias, `as` name,
  definition `=`, destructuring `=`, variant name, field name; and the lambda and branch
  arrows).
- dedupe: `closed_operator` (a closed, non-reserved run, `..` excepted): `paren_operator` and
  `paren`'s operator reference; `op_run` and `reserved_run` moved beside it.
- dedupe: `span_of` (a token's span) under `span_of_current` and `span_at`; `push_node` for
  the four `Node` literals (`finish`, `missing`, `Eof`, `File`).
- simplify: `header` maps the first token to its `Effects` constructor and whether `module`
  must follow (were the integers 1, 2, 3); `bump_n` and `bump_to_boundary` replace seven
  counting and boundary loops (`eat_word`, `chain`, `paren`, `exposed`, `infix`,
  `skip_to_boundary`, `decl`); `exposing` and `type_decl` lose their `loop`/`break` forms.
- polish: `QUALIFIED` names the symbol a qualified name gets (was `NO_SYM - 1`); `definition`
  moved to `module.rs` beside `annotation`; `limit_depth` uses the imported `Syntax`;
  `application`'s negation mark is `neg` (was `n`, also a count elsewhere).
- changed above: in `mod.rs` `eat_word`, `skip_to_boundary`, `file`, `parse`, `limit_depth`,
  `paren_operator`, `span_of_current`, `span_at`, `finish`, `missing`; in `module.rs`
  `header`, `manager_field`, `exposing`, `exposed`, `import`, `infix`, `decl`, `value_decl`,
  `type_decl`, `variant`, `definition`; in `expr.rs` `expr`, `application`, `chain`, `term`,
  `paren`, `lambda`, `case_expr`, `let_expr`, `let_def`; in `patterns.rs` `pattern`,
  `pattern_part`, `param`, `pattern_term`; in `types.rs` `tipe`, `type_app`, `type_term`.
- removed: `expr.rs` `record` and `list`, `types.rs` `record_type_body` (into the
  combinators).
- kept: in `mod.rs` `ParseOptions`, `Ctx`, `CTX_WORDS`, `Effects`, `Parser`, `Mark`, `n_sig`,
  `at_end`, `peek`, `peek_at`, `col_at`, `at_boundary`, `continues`, `continues_at`, `aligned`,
  `pos_adjacent`, `adjacent`, `at_ctx`, `at_ctx_at`, `sym_at`, `after_prev`, `mark`, `bump`,
  `at_word`, `eat`, `repeat`, `expect`, `error`, `enter`, `leave`, `begin_item`, `end_item`,
  `check_effects`, `flag_items_at`; in `module.rs` `span_from`, `module_name`,
  `effect_manager`, `port_decl`; in `expr.rs` `term_start_at`, `starts_term`,
  `starts_neg_term`, `starts_block`, `block`, `neg_term`, `at_negated_argument`,
  `field_name`, `if_expr`; `starts_pattern_term`, `starts_type_term`.

## E4 (syntax), milestone mode — baseline (2026-12-04)
Commit 0b28e92. Scope: `git diff --name-only milestone-E3..HEAD` (the lexer, the parser,
`shape`, `ast`, `walk`, `messages`, `cst`, `dump`, the syntax tests, `mutate`, the harness
files moved onto accessors, the fuzz target), 10,114 lines in scope (lex 1,191, shape 1,089,
parse/mod 794, ast 699, corpus/mod 1,576). Dependencies: 89 crates in the normal tree, none
added or removed by E4 (one fuzz target removed). clippy clean; with `-W unused -W dead_code
-W unreachable_pub -W clippy::redundant_pub_crate`: no unused or dead code, only visibility
style (`pub(crate)` in private modules, 141). Full release suite at dde1cab: 71 binaries,
423 passed. Benchmarks: `docs/perf-log.md` (E4 CP1, CP4) and the CP5/CP6 callgrind numbers
above.
- delete: `SyntaxKind::is_pattern` (29afd64). Its callers, `children_where` and `last_child`,
  went in CP4; grep over crates/ and fuzz/ finds only the definition.
- delete: `Exposing::names_into` (95c8aed). No caller at HEAD or at milestone-E3.
- dedupe: the step to a previous sibling, written three times (`ast::Children`,
  `SyntaxTree::children`, `limit_depth`'s heights), is `cst::Children`, built by
  `SyntaxTree::children_rev`; `children`, `analyzable`, `flag_items_at`, `limit_depth` and the
  views' `children_rev` read it. Broken once each (no reverse in `flag_items_at`, no `+ 1` in
  the heights, no reverse in `children`): tests red each time. Callgrind against CP6:
  w1-typical-8000 syntax -0.16%, main -0.13%; w2-longline-800000 syntax +0.02%, main +0.12%.
- dedupe (tests): `views.rs` parses through one helper (`tree` is `parsed` with the default
  options); its file doc says what the file tests since CP4 (af82224).
- flatten: `Syntax::first_token`, a one-line forwarder with one caller (`name_token`), gone
  (1dbbc45).
- polish: `mutate.rs` reads the module's items with `items_into`, as the other harness readers
  do (6c11ab8); the fuzz target's module doc rewrapped to 100 columns (c5117e8).
- simplify: each `Pick` is built with its view's kind (`views!` gives every view a `KIND`), so
  `Pick` holds `OnceLock<Option<u64>>`: the per-call kind compare, the never-taken fallback
  and the wrong "last served" doc are gone; `nodes` debug-asserts the kind. Callgrind through
  main against the previous step: w1-typical-8000 -0.84%, w1-broken-1000 (w1-typical-1000
  with a broken declaration appended, so every accessor takes the errored-tree path) -0.55%.
- tried, reverted: `bind`'s `KEPT` replay as two strict passes (-15 lines): +4.8% through main
  on w1-broken-1000. The replay stays; the perf log now names it as kept, with this number.
- polish: `shape`'s `Pick`, `nodes`, `Flow` and `bind` are `pub(crate)`: only `ast.rs` uses
  them; outside the crate the module's interface is `conforms`, the table, and
  `Elem`/`elements_rev` (tests/shape.rs). Two rustdoc private-link warnings gone.
- dedupe: `shape::OP` is `TokenKind::is_op_char`'s range `Plus..=Bang` as a bit range, not a
  second list of the 15 kinds (value checked equal by a temporary const assert).
- polish: the views' `KIND` is `pub(crate)` (review note 1: only the Picks read it) (ea4ac99).
- review (simplicity-auditor, REVIEW, 0b28e92..207e86f): CLEAN, no blockers.
- deferred to full pass: seven rustdoc warnings that predate E4 (`parse/mod.rs`'s module doc
  links to its private submodules; `lib.rs`'s `lex`/`parse` function-or-module ambiguity).
- conventions: CST access through the shape table's named items; the parser's combinators
  and `expect`/`expect_word`; kept optimizations named in the perf log.
- full gate at ea4ac99: release suite 71 binaries, 423 passed; self-snapshot 0 differences;
  negative check 0 mismatches (3,300 mutant cases, 14,184 modules); fuzz 60 s each, seeded
  with 300 frozen inputs: `parse_roundtrip_wellformed` 2,053 runs, `lex_roundtrip` 74,777,
  `analyze_no_panic` 12,071, no crash.
