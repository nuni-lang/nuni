# Milestone 1 — Vertical slice and the oracle

Conforms to `docs/architecture.md` (blueprint final). There are no Lessons yet, because no
review log exists. This milestone writes `docs/conventions.md`.

## Goal
A tiny module goes through every stage of nuni:
- `nuni dump tokens|cst|types` prints each stage.
- `nuni_parity run --project <dir>` builds the module with the official elm 0.19.1, offline and in an isolated `ELM_HOME`, caches the raw output, decodes the `.elmi`, writes both parity records, and reports any mismatch. A mismatch makes it exit 1.

This proves `.elmi` decoding on real elm/core artifacts, and that the parity checks can fail.

## Scope
**M1 subset**, the source nuni accepts in this milestone:
- a module header `module M exposing (..)` or `exposing (a, b)`;
- top-level value declarations `name p1 … pn = expr`, where each `pi` is a variable or `_`;
- optional annotations `name : T`, where `T` is built from type variables, `->`, parentheses and `Int`, `Float`, `String`, `Char`;
- expressions: integer, float, string and char literals; local and same-module top-level variables; `\p … -> e`; application; parentheses;
- line comments and nested block comments.

**Rules M1 must implement with Elm's phases**, checked against Elm 0.19.1 sources:
- **Syntax:**
  - a genuine parse error;
  - tabs;
  - an annotation not followed by a definition of the same name (`Parse/Declaration.hs:107`).
- **Names:**
  - an unbound variable;
  - shadowing by a parameter or lambda binder of any local or top-level name (`Canonicalize/Environment.hs:140`);
  - a duplicate parameter;
  - a value cycle, CYCLIC VALUE. Only zero-parameter definitions get dependency edges, and only for direct uses that are not under a lambda; definitions with parameters get none (`Canonicalize/Module.hs:70-117,187-202`). So `x = x` is rejected at Names, while `x = \_ -> x` passes Names (and then fails Types with INFINITE TYPE, because top-level definitions are monomorphic within their SCC); a duplicate top-level definition (NAME CLASH, `Canonicalize/Environment/Local.hs:62`);
  - an unknown or duplicate name in `exposing` (`Canonicalize/Module.hs:225-277`).
- **Types:**
  - mismatches, including a rigid variable meeting a literal (`x : a` with `x = 1`);
  - infinite types.

**Type variable classes** come from the name prefix, exactly as in Elm (`Data/Name.hs:164-174`):
a variable whose name starts with `number`, `comparable`, `appendable` or `compappend` has
that class. nuni's annotation lowering and the harness normalizer both apply this one rule. Unification between classes, rigid variables and concrete types follows `Type/Unify.hs` at 0.19.1.

**Literal types and builtins:**
- Literal types use the fixed canonical names `elm/core:Basics.Int`, `Basics.Float`, `String.String` and `Char.Char`.
- elm/core is not loaded in M1. `Int`, `Float`, `String` and `Char` in annotations resolve to these names.
- Any other construct is a Syntax diagnostic, never a panic. The exceptions are an unknown uppercase type in an annotation and an unknown export, which are Names errors as in Elm. Fixtures avoid names that Elm imports by default (`pi`, `identity`, …), because elm/core is not loaded.
- For the milestone projection, M1 checks phases up to and including Types.

**Not in scope:**
- imports, packages and the parallel scheduler (M3);
- the SIMD lexer and cargo-fuzz (M2);
- recheck logic: M1 builds only the crate skeleton and its signature;
- `.elmo` decoding: M1 only stores the `.elmo` bytes;
- the corpus and mutants (M2);
- elm 0.19.2 and 0.19.3.

## Current state
- **Repository.** An untracked `cargo new` skeleton (`Cargo.toml`, a hello-world `src/main.rs`, `.gitignore`). The workspace replaces it.
- **Toolchain.** Spike: `nightly-2026-11-04` (rustc 708c94ef0) is now installed with rust-src, miri, rustfmt and clippy, and its Polonius default was verified.
- **Elm binary.** Spike: SHA-256 `f8f12a61…092e` is the hash of the *gunzipped* binary. The `.gz` file hashes to `e44af52b…155c`.
- **Package cache.** `~/.elm/0.19.1/packages` holds elm/core 1.0.5, elm/json 1.1.3 and 1.1.4, bytes, html, random, time, virtual-dom and elm-explorations/test.
- **Encoding facts** the design depends on (the full list belongs in the `elmbin` module docs, with citations):
  - `.elmi` is a bare `Data.Binary` `Interface` (`Build.hs:730`).
  - `artifacts.dat` is `ArtifactCache { Set Fingerprint, Artifacts { Map Raw DependencyInterface, GlobalGraph } }`. The interfaces come before the objects.
  - `Fingerprint` is `Map Pkg.Name Version`. A `Version` is three `Word8`s, or a `255` byte followed by three `Word16`s (`Elm/Version.hs:120-139`).

## Design

### Workspace
- `rust-toolchain.toml` pins `nightly-2026-11-04`, with the components listed in the architecture plan.
- Workspace crates live in `crates/`, with the crate graph exactly as in the architecture plan. `panic = "unwind"` is set in every profile.
- **Lints:** `deny(unsafe_code)` except in `nuni_base` and `nuni_syntax`; `missing_docs` warns; clippy runs with `-D warnings`.
- **Dependencies:**
  - Frontend crates and `nuni` have none.
  - Dev-dependencies are allowed everywhere.
  - `nuni_parity` may use `serde`, `serde_json`, `ureq`, `flate2` and `sha2`.
- `docs/conventions.md` records the crate rules, error handling, doc style (every module opens with its algorithm and its citations), test layout and naming.

### Frontend (M1 subset)
- **`nuni_base`:**
  - the types from the architecture plan's Interfaces;
  - `LineIndex` built from comment ranges supplied by the lexer;
  - the deterministic interner (local tables, merge, lock-free resolve, append-only, and a seeded-permutation debug mode);
  - an index vector.
- **`nuni_syntax`:**
  - a scalar lexer producing `Tokens` and the parser view, laid out as in the architecture plan, with trivia tokens, nested block comments and `Invalid` tokens;
  - a recursive-descent parser emitting postorder nodes, with `Error`/`Missing` nodes and column-1 recovery;
  - the nesting limit of 512 → `Limit`, as in I5;
  - `NameSyms`, `verify()` (I3) and `print`.
- **`nuni_ir`:** the HIR, `TypeTable`, `def_scheme`, `expr_type` and `Interface` types. `nuni_sema` and `nuni_recheck` both use them.
- **`nuni_sema`:**
  - canonicalization: local and top-level resolution, plus the Names rules above;
  - Tarjan SCCs;
  - level-based inference, where an integer literal gets a flexible `number`, annotations become rigid and annotated definitions are generalized first;
  - an occurs check;
  - output to a hash-consed `TypeTable`, `def_scheme`, `expr_type` and `Interface`;
  - a `DiagCode` and a phase on every diagnostic.
- **`nuni_driver`:**
  - `check` runs the three phases serially on **one spawned 64 MiB-stack thread**;
  - outputs are sorted;
  - verdicts use the architecture plan's precedence.

  `nuni dump` also runs its work on such a thread.
- **`nuni`:**
  - `dump {tokens,cst,types} <file> [--json]`. `types` prints `name : type` for every top-level definition, using Elm-style variable names. The formats are documented in `--help`.
  - `check <dir>`.
- **`nuni_elm_project`:** a std-only JSON reader, enough to read `elm.json` and build a `Project` from its source directories. Dependencies are read but not loaded.

### `nuni_parity`
- **`normtype`.** Printer, parser and comparator for the normalized type grammar. Class prefixes follow the rule above.
- **`record`.** Parity-record JSONL. nuni's `types` lists every top-level definition, whether or not it is exposed, because the oracle's rewrite-exposing `.elmi` exposes everything.
- **`elmbin`.** Decodes the 0.19.1 `Data.Binary` subset: `Interface`, `DependencyInterface`, `Annotation`, `Can.Type` (including the inline-arity tags), unions, aliases, binops; `FieldType` (with its `Word16`), names, packages, canonical module names; `Version`, `Fingerprint`, maps, sets, lists and `Maybe`.

  `read_artifacts_ifaces(path)` returns the interfaces and the byte offset where they end. All reads are bounds-checked. A preallocation never exceeds the bytes remaining. Malformed input gives `Err(offset, what)`.
- **`oracle`.**
  - **Binary.** Download `binary-for-linux-64-bit.gz`, gunzip it, check SHA-256 `f8f12a61…` of the result, and publish it to `$NUNI_CACHE/bin/elm-0.19.1`.
  - **Environment.** `ELM_HOME=$NUNI_CACHE/elm-home`, holding a copy of `~/.elm/0.19.1` at `$NUNI_CACHE/elm-home/0.19.1/`. Every fixture's `elm.json` pins elm/core 1.0.5 and elm/json 1.1.3.
  - **Publishing.** Every persistent write stages in a unique temporary path in the same directory as its destination, verifies, then publishes with `rename`. If the destination already exists, that counts as success and the staged copy is discarded. No final path is ever written in place.
  - **Invocation.** Each run gets a **fresh copy** of the project with no `elm-stuff/`, and the copy is asserted clean. The variant is applied: `pristine`, or `rewrite-exposing`, which makes every header `exposing (..)`. Then it runs `unshare -rn elm make <paths> --output=/dev/null --report=json`, which has no network, with a 60 s timeout.
  - **Cache key.** A hash of the exact bytes handed to elm (after the rewrite, including `elm.json`), the variant, the invocation (arguments, module list, verdict method) and the runner version.
  - **Cached outcomes.** Exactly three: exit 0; exit 1 with `"type":"compile-errors"`; and `"type":"error"` whose title is the import-cycle title.

    Everything else is an `oracle-failure`: other `"type":"error"` reports (missing packages, bad `elm.json`, network), timeouts, signals and non-JSON output. It is reported and never cached.

    A cache entry holds the exit code, the report, and every `.elmi` and `.elmo` file's bytes.
  - **Missing binary.** Off Linux x86-64, oracle tests are skipped with a visible message. On Linux x86-64, a binary that is missing or fails verification, or an unusable `unshare -rn`, is a failure, not a skip. `NUNI_REQUIRE_ORACLE=1`, which acceptance uses, also turns any skip into a failure. M1 commits no oracle output.
- **`phase`.** A committed table mapping report titles to phases, taken from `Reporting/Error/{Syntax,Import,Canonicalize,Type,Pattern,Main}.hs` at 0.19.1.
  - A title that appears in two classes, such as `TOO MANY ARGS` in Canonicalize and in Type, carries a message pattern that decides between them.
  - An unmapped title gives `excluded` with the reason `unmapped-title`. It is counted, never guessed.
  - `"type":"error"` follows the architecture's cycle rule.
- **`run --project <dir>`.**
  - Oracle verdicts and phases come from the pristine run. Oracle types come from the decoded, normalized rewrite-exposing run.
  - nuni's records come from `nuni_driver`.
  - It compares `verdict` and `phase` (Gate A, after the milestone projection) and `types` (Gate B, accepted modules only). `first_error` is written and reported as a metric, never as a mismatch. `types_alias` and `resolved` are not compared until M4 and M3. The project ID for a fixture is `test:<path relative to the repo>@<sha12 of its input hash>`, derived by the harness for both sides.
  - Records are joined per module. A module present on only one side is a mismatch. When a fixture carries an `-- expect:` header, the oracle's verdict and phase are also checked against it.
  - Exit 1 on any mismatch, after listing them all. Exit 2 if there is no mismatch but some record is `excluded`, `limit`, `internal` or `oracle-failure`.
- **Verdict method.** Compare method (a), one invocation per module path, with method (b), one invocation listing all paths, on two fixtures:
  - `verdict-method/blocked`: `A` has a syntax error, `B` imports `A`, and `C` is independent and valid;
  - `verdict-method/cycle`: `X` and `Y` import each other.

  Evidence is the target's `.elmi` in its fresh copy, together with the report. Record the winner in Amendments and in the architecture plan's Risks row.
- **`conformance`.** Parses headers, runs nuni and the oracle, and checks both against the header.
- **`spec-coverage`.** Rule IDs in `docs/spec/*.md` against the `nuni-test:` lines.

### Spec skeleton
- `docs/spec/00-introduction.md` covers scope, normative wording, rule-ID conventions, notation, and the relation to Elm 0.19.1 and the ledger.
- `docs/spec/01-lexical.md` defines `lex.comment.nested`, `lex.whitespace.tab-forbidden` (with oracle-judged cases for a tab inside a comment and inside a string) and `lex.literal.number-class`, each with a conformance test.

## Invariants & verification
- **I1 and I3** are debug-checked on every lex and parse.
- **I2** is checked over every fixture, plus 2,000 seeded inputs. Half are uniform random bytes; half are produced by splicing fixture tokens (cutting, duplicating and inserting tokens).
- **I5:** a test with 100,000 nested parentheses, lambdas and block comments gives `Limit` or diagnostics, never a crash. So do 20,000 chained definitions `xN = \_ -> xN-1`, whose types nest without CST nesting; the type-depth limit is 10,000.
- **I12:** `dump tokens|cst|types --json` and the `check` diagnostics are identical under two interner seeds, across all M1 fixtures.
- **Decoder.** For every exposed value, union, alias and binop (name, associativity, precedence) of elm/core 1.0.5 and elm/json 1.1.3, the decoded interface must match `docs.json` under this projection: values and binops compare in full; an `OpenUnion` compares its constructors and their argument types; a `ClosedUnion` compares its name and parameters, with `cases: []`; a `PrivateUnion` or `PrivateAlias` must be absent from `docs.json`. The alias-preserving normalized form is compared, after qualifying the `docs.json` names.
  - Robustness: truncations at every 97th byte before the interface end offset must give `Err`. Truncations after it give `Ok`, identical to the untruncated result. 500 seeded byte-flip mutants of the interface prefix, and truncations of an oracle-produced `.elmi`, must never panic. Truncating an `.elmi` must give `Err`.
- **The checks can fail.**
  - `normtype`: `parse(print(t)) == t` for 10,000 generated types, and whitespace is ignored.
  - For each generated `t`, a single-point mutation must compare unequal: changed `Con`, changed class, swapped variables, changed arity, a field renamed or removed.
  - `run` on a fixture whose nuni record is corrupted by a test hook, and on one with a module missing from one side, must exit 1 and name the module.
- **End to end.** `tests/parity-fixtures/m1-*/` covers: literals, lambdas, polymorphic identity, rigid annotations, classed annotations (`x : number`), an infinite type (`f x = f`); shadowing, an unbound name, a value cycle, `x = \_ -> x 1` and `f a = g a` with `g = f` (both accepted), `x = \_ -> x` (reject types), a name clash, a classed mismatch (`x : comparable` with `x = 1`, as Elm decides it), an `exposing` error; a genuine syntax error (`x = = 1`).

  Each carries a conformance-style `-- expect:` header, and `run` gives zero mismatches.
- **Verdict precedence.** Unit tests cover Syntax, Names, Types, Limit and Accept.

## Performance workloads
None gated. Lexing, parsing and decoding are O(n); inference is near-linear for the subset.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M1-1 | `docs.json` as the decoder's oracle (values, unions, aliases, binops) | 20 hand-checked signatures | Mechanical and complete. It is stronger than the architecture plan's criterion and includes it. | OPEN |
| M1-2 | Harness crates `serde_json`, `ureq`, `flate2`, `sha2` | hand-written | Harness only. | OPEN |
| M1-3 | Dev-dependencies allowed in frontend crates | none | Test-only, never shipped. | OPEN |
| M1-4 | Fixed canonical literal types; elm/core not loaded | load core now | Keeps the slice thin; M3 replaces it. | OPEN |
| M1-5 | Offline oracle (`unshare -rn`) with `ELM_HOME` copied from `~/.elm` | network downloads | Reproducible and verified by spike. A network attempt is an `oracle-failure`. | OPEN |
| M1-6 | Title→phase table with message disambiguation; unmapped titles excluded | guessing a default phase | Gate A must never rest on a guess. | OPEN |

## Risks & mitigations
| Risk | Mitigation |
|---|---|
| `docs.json` qualification differs from the interfaces. | Normalize both through `normtype`. If a systematic gap remains, fall back to 20 hand-checked signatures and record it in Amendments. |
| No `.elmi` is produced for a rejected module. | Types come from accepted modules only. |

## Checkpoints
1. **Workspace, toolchain, conventions, `nuni_base`.**
   - Tests: interner determinism, append and permutation; `LineIndex` columns with CR in whitespace and in comments.
   - Accept when: build, test and clippy pass; `cargo tree` shows no edge forbidden by the architecture plan.
2. **`normtype` and `record`.**
   - Tests: round-trip, whitespace, and the mutation-inequality tests.
   - Accept when: they pass.
3. **`elmbin` decoder, plus `nuni_parity decode <file>`.**
   - Tests: the `docs.json` comparison for elm/core and elm/json; the robustness corpus.
   - Accept when: there are zero mismatches and no panics.
4. **Oracle runner, cache and phase table, plus the verdict-method experiment.**
   - Tests:
     - a second run is a cache hit;
     - changing the invocation changes the key;
     - an interrupted write leaves no entry;
     - an `oracle-failure` (bad `elm.json`) is not cached;
     - concurrent cold runs (8 threads) leave one valid binary and one entry;
     - an unmapped title is excluded.
   - Accept when: a fixture yields a verdict and decoded types, and the verdict method is recorded.
5. **Frontend slice:** lexer, parser, sema, driver, `nuni dump`, `nuni check`, `nuni_elm_project`.
   - Tests: I1, I2, I3, I5, I12; inference unit tests; dump snapshots; verdict precedence.
   - Accept when: `x = 1` dumps as `x : number`, and every `m1-*` fixture matches its `-- expect:` header.
6. **End to end, conformance and spec.**
   - Accept when:
     - `run` exits 0 on every `m1-*` fixture, meaning zero mismatches and zero excluded, limit, internal or oracle-failure records, with `NUNI_REQUIRE_ORACLE=1`; the corrupted and missing fixtures exit 1;
     - `x = 1` normalizes to `number0` on both sides;
     - the three conformance tests pass against nuni and the oracle;
     - `spec-coverage` passes.

## Amendments
- Close (acceptance): `ModuleSource` gains `in_source_dir`; source-directory modules without a header are rejected (MODULE_NAME_MISSING, 1010), and a module needs at least one declaration. Elm 0.19.1 rejects both (`Build.hs` `crawlModule`, `Parse/Module.hs` `chompDecls`); every M1 fixture had a header and a declaration. `nuni_parity` exits 2 when a command cannot run, keeping 1 for mismatches.
- Checkpoint 6: elm 0.19.1 writes source excerpts into `--report=json` messages without escaping raw tabs and other control characters, which strict JSON forbids. The runner escapes raw control bytes inside JSON strings before parsing (`escape_raw_controls`); without this both tab conformance tests were `oracle-failure`. No failure had been cached, because failures never are.
- Checkpoint 6: the conformance runner checks nuni against the oracle and the oracle against the header. nuni therefore matches the header too, except where a header cites a ledger entry, which M1 has none of.
- Checkpoint 5 (review): every inference type walk (occurs check, generalization, generic-variable collection) carries visit marks, and instantiation records copied nodes. Walks are linear in the distinct nodes of a shared type: a 1 KB module whose type is a DAG doubling per parameter took 2.6 s at K=22 and hung at K=40, and now checks at K=40 in well under a second. The type printers (`display_type`, the harness `to_raw`) cap the tree expansion, at 100,000 and 1,000,000 nodes.
- Checkpoint 5 (review): `\r` advances the Elm column inside single-line string and char literals as well as comments (`Parse/String.hs:213`). The lexer exposes these ranges as `cr_ranges`, which feed `LineIndex`.
- Checkpoint 5: the architecture's signature `recheck(&TypedIr, &DepInterfaces) -> Result<(), Vec<RecheckError>>` returns a `RecheckStatus` in M1 (`Consistent` or `NotImplemented`), so a caller can never mistake the skeleton for a passed check. M4 may drop the status once recheck is complete.
- Checkpoint 5: the inference work budget (I5) is `64 × (expressions + patterns + annotation nodes) + 100,000`, and instantiation copies, type walks and occurs checks count against it. Without this, chained definitions `xN = \_ -> x(N-1)` (N generic variables each) cost O(N²) time and memory: 12 s and 4.5 GB at N = 4,000 before the type-depth limit could fire. Now they give `Limit` in 0.15 s. Decision rule: if any corpus module gets a `WORK_LIMIT` (M2 onward), raise the constant and record the corpus maximum.
- Checkpoint 5: Elm columns are computed incrementally in the lexer. Recomputing from the start of the line for every token was O(n²) on long lines; a 100,000-token line took minutes.
- Checkpoint 4, verdict method: **method (b) is used**, one `elm make` invocation listing every module path. Measured on `verdict-method/blocked`: A (syntax error) appears in the report; C (independent) still compiles to `C.elmi`; B (imports A) is neither reported nor compiled. So a module with a report entry is rejected (phase of its first problem), a module with an `.elmi` is accepted, and any other module is blocked. Method (a), one invocation per module, gives the same verdicts with N runs (B's run reports only A's error). On `verdict-method/cycle`, both methods give one project-level `IMPORT CYCLE`. Pinned by `verdict_method_b_on_blocked_and_cycle_fixtures`.
- Checkpoint 4: the phase table is generated from the all-caps string literals of each `Reporting/Error/*.hs` module (120 titles, plus 4 runtime Syntax prefixes). The only title shared between classes is `TOO MANY ARGS` (Names and Types), decided by the message with whitespace collapsed (Elm wraps at 80 columns): Canonicalize says "needs … but I see"; Type says "expects … but it got" or "is not a function, but it was given"; any other wording is unmapped. On an import cycle only the modules Elm names are `project-error`; the rest are `excluded` (`build-failed`).
- Checkpoint 3: the truncation and byte-flip tests on an *oracle-produced `.elmi`* move to checkpoint 4, because no `.elmi` exists before the oracle runner does. The `artifacts.dat` robustness tests stay in checkpoint 3.
- Checkpoint 3: added a second decoder oracle for Gate B's alias-*expanded* form: every exposed value's `docs.json` type, expanded by an independent alias expander over the `docs.json` alias definitions, must equal the decoder's expansion. Plus unit cases for Holey and Filled aliases and extension-record merging, because elm/core and elm/json barely use parametric aliases.
- Checkpoint 2: the plan counts "`oracle-failure` records", but the architecture's verdict enum has none. An oracle failure is recorded as `excluded` with a reason starting `oracle-failure`, so `run`'s exit 2 covers it. (Internal: the format is unchanged.)

## Review history
- Round 1 (DRY-RUN, VERIFIER, FAILURE-MODES): 12 blockers raised, 11 distinct. All fixed, 4 cuts applied, none rejected. Two spikes were run: the pin moved to `nightly-2026-11-04`, and the SHA was confirmed to be of the unzipped binary. Changes: Names and Syntax rules that the subset reaches; the class-by-prefix rule; the title→phase table; cacheable outcomes, offline runs, timeout and exact-bytes key; fresh copies, and separate verdict-method fixtures; atomic publication beside the destination; `ELM_HOME` layout; truncation semantics; checks that can fail; the 64 MiB thread and the nesting limit.
- Round 2: FAILURE-MODES confirmed every fix and raised 2 new blockers, both fixed. The unprotected `unshare` fallback is removed (skip instead). `run` exits 2 on excluded or failed records, and checkpoint 6 requires a clean exit 0. Added `NUNI_REQUIRE_ORACLE`. VERIFIER New 1 also fixed: the decoder check now defines how unions are projected (Closed unions have no cases, Private ones are absent). New 2 was already resolved by removing the fallback. DRY-RUN round 2: oracle verdicts are checked against `-- expect:` headers; Elm's direct-use rule for value cycles and the NAME CLASH rule were added; skipping is allowed only off Linux x86-64.
- Closing check (DRY-RUN): 2 blockers, fixed. The accepted self-reference fixtures are now well typed (`x = \_ -> x` is an infinite type), and the fields `run` compares are defined. Also applied: `Unify.hs` cited for class unification, tab-in-comment and tab-in-string cases, a type-depth test, Names for unknown types and exports, and `nuni_ir` named.
- blueprint final

## Facts verified (moved from the architecture plan, M4)
- **Kernel code.**
  - Kernel variables generate no constraint (`Type/Constrain/Expression.hs:49`).
  - Kernel code is allowed only for `elm` and `elm-explorations` (`Elm/Package.hs:83`).
  - A kernel import needs `src/Elm/Kernel/X.js` to exist (`Build.hs:305`).
  - Infix declarations are parsed only in kernel projects (`Parse/Module.hs:81`).
  - Port and effect-module misuse is a syntax error (`Parse/Module.hs:107-138`).
- **Error classes** are `BadSyntax`, `BadImports`, `BadNames`, `BadTypes`, `BadMains`, `BadPatterns` (`Reporting/Error.hs:53`; this is declaration order). Elm *evaluates* them in the order syntax, imports, canonicalize, typeCheck, nitpick (patterns), optimize (`main`), and each phase short-circuits the next (`Compile.hs:44-45`).
- **Imports.**
  - Imports resolve per package, against direct dependencies only (`Details.hs:333,443`).
  - Not-found and ambiguous imports are `BadImports` on the importer (`Build.hs:278-309`).
  - A cycle fails the whole build (`Build.hs:585`).
- **`main` checks** run in every module that defines `main` (`Optimize/Module.hs:194,246`).
- **Applications.** Modules built as an application belong to `author/project` (`Package.hs:117`).
- **Lexing.**
  - Columns count characters (`Parse/Variable.hs:308`).
  - `\r` in whitespace adds no column, but adds one inside comments (`Parse/Space.hs:146,170,234`).
  - NUL is valid in comments and strings (`Space.hs:161`, `String.hs:205`).
