# Milestone 2 — Lossless syntax at speed

Conforms to `docs/architecture.md` (amended where marked); reads the M1 Lessons, conventions and
perf Deferred list. Elm citations are to the `0.19.1` tag (`git show 0.19.1:<path>`).

## Goal
- Every elm 0.19.1 construct except GLSL (each listed in spec 03) lexes and parses into the
  lossless, recovering CST.
- `nuni_parity corpus` pins, fetches and stages the latest version of every package 0.19.1
  builds, plus the brief's apps, and builds the oracle side offline. The yield is reported.
- `nuni_parity corpus check --through syntax` and `negative check` are 100% on Gate A.
- `nuni_parity bench parse` gives lex+CST at 1M lines/s or more (corpus average, one thread).
- Spec chapters 01 (lexical, completed), 02 (layout) and 03 (grammar) are written, every rule
  tested.

## Scope
- **Builds:** in `nuni_syntax`, the full lexer and SIMD twin, the full parser with recovery and
  every Syntax-phase rule, typed views and `ParseOptions`; `nuni_elm_project` reading a
  package's `name`; `fuzz/`; in `nuni_parity`, the corpus, the syntax negative suite, the I9
  syntax suite, `bench parse`, the oracle phase profile, and the Unicode generator with its
  differential test.
- **Not in M2:** imports and names beyond M1 (M3), types beyond M1 (M4), the 0.19.2 and 0.19.3
  binaries, `analyze_no_panic` (M3), `dump ast` (M4).
- **Sema** keeps M1 behaviour on the M1 subset; any other construct lowers to `Error` with a
  Names diagnostic `UNSUPPORTED` (M2-D6). The ledger is built only if needed (Risks).

## Current state
At `milestone-1`: the lexer wrongly reserves `alias`/`infix`/`effect` (`lex.rs:125-133`) and makes
`DocComment` trivia (`Invalid` significant and line-end literals are kept);
`parse(Lexed, FileId) -> (SyntaxTree, LocalInterner)` covers the M1 subset (22 kinds;
`children()` allocates). Canon pairs annotations (`canon.rs:97-180`); the driver finds headers by
`ModuleHeader`; the loader names packages `"package"` (`nuni_elm_project/src/lib.rs:122`). The
oracle copies only `.elm`/`.json` (`oracle.rs:337-360`); `run_project` always builds the
`exposing (..)` rewrite; conformance compares through Types; only verdicts are cached.

**Spikes** (scratch, deleted): list-extra 8.7.0 built offline as a root and a dependency (test
deps resolved too). With only elm/core 1.0.4 staged and
the registry listing 1.0.5, offline Elm silently built against 1.0.4: the offline solver skips
unstaged versions (`Deps/Solver.hs:301-315`) and never goes to the network. elm/core 1.0.5
builds as a root only with its `src/Elm/Kernel/*.js`. `/all-packages`: 3,044 packages, 17,021
versions, 224 KB; per-version `elm.json` needs `Accept-Encoding`.

## Design

### Lexer
- **Reserved words** are only `if then else case of let in type module where import exposing as
  port` (`Parse/Variable.hs:70-81`). `alias`, `infix`, `effect`, `left`, `right` and `non` lex
  as lower names; the parser recognizes them in position.
- **Significant tokens:** lower, upper and qualified names; int, hex, float, char, string,
  triple-quoted string, GLSL; one token per operator *character* (amended at CP2: the parser
  groups byte-adjacent ones; `.field` is a `.` touching a lower name); punctuation; keywords;
  `Invalid`; and **doc comments**. Elm's
  whitespace stops at `{-|` (`Parse/Space.hs:187-190`), so a misplaced doc comment is a syntax
  error. This amends architecture D3: the parser sees doc comments, and no other trivia.
- **Trivia:** whitespace, newlines, line and block comments, tabs. Unterminated: a single-line
  literal ends at its line end, a block comment at EOF, each with a Syntax error.
- **`NameSyms`** keeps its M1 shape, one entry per name-bearing token, so sema never re-hashes
  text: a qualified name gives `(qualifier, name)`; the first character of an operator run
  gives `(NONE, run)` (amended at CP2).
- **`sig_col`** holds the `u16` Elm column, plus a bit set when the token's Elm position (row,
  `Word16` column) equals the previous significant token's end, computed by both lexers (I4).
- **Identifiers** follow GHC `Data.Char` in the 0.19.1 build. `nuni_parity unicode-tables`
  writes `nuni_syntax/src/unicode_tables.rs` from a pinned UCD file (URL and SHA-256).
  - The differential test checks every non-surrogate code point as lower start, upper start and
    continuation against per-module oracle verdicts, cached.
  - If no UCD version matches, the oracle-derived table and its generator are committed.
- **SIMD twin** (`lex/simd.rs`, inside I11's unsafe-allowed module): 64-byte blocks classified
  into `std::simd` bitmasks; the scalar lexer is its oracle (I4); D4 is applied at close.

### Parser
- **Interface.** The M1 signature gains `ParseOptions { kernel, package }`, from `Package.name`
  (M2-D3): a `/` means package, author `elm`/`elm-explorations` means kernel (`Elm/Package.hs:83`);
  the loader reads `name` from `elm.json`; application names have no `/`.
- **The parser owns every Syntax-phase rule:**
  annotation pairing at the top level and in `let` (`DeclDefNameMatch`, `DefNameMatch`; the
  canon check is removed); the full `checkEffects` table (`Parse/Module.hs:108-137`); infix
  declarations kernel-only (`:81`); doc comments only after the header and before a declaration
  (`Parse/Declaration.hs:55-62`). `port` and `effect` headers stay one `ModuleHeader` kind with a keyword child, so the driver
  and canon are untouched. The port and effect rules leave the architecture's `elm_compat` row
  (amended).
- **Layout** (`Parse/Space.hs:62-83`). Elm's columns are `Word16`, so every test compares
  `sig_col as u16`: a fresh line has column 1; an indented token is past the indent and past 1;
  an aligned one equals the indent. The line-start bit no longer decides boundaries. `case`
  branches and `let` definitions align on the first. Spec 02 states the wrap, tested past
  column 65,536 (M2-D8).
- **Adjacency, per Elm site.** Byte adjacency (`sig[k-1] + 1 == sig[k]`) decides access
  (`accessible`, `Parse/Expression.hs:81-90`), prefix negation (`possiblyNegativeTerm`,
  `:336-341`), and inside `(` the steps operator-then-`)` and `-`-then-term. The position bit
  decides minus versus a negated argument (`chompExprEnd`, `:289`), and, on the token after
  `(`, the operator-reference and unit branch (`tuple`, `:131-134`); `( )` is a syntax error.
  Bare-`\r` conformance tests for each site, including `(\r-)`, `(\r+)`, `(\r)` and `( )`.
- **Definitions** are one node wrapping `[doc?, annotation?, name, params, body]` (Elm's
  `Decl.Value`); the module doc is a child of the header. Infix declarations sit between the
  imports and the other declarations (`chompModule`).
- **Spines are flat:** `EBinOps` (operands and operators alternating), `ECall`, `EIf` for an
  `else if` chain, `TArrow`, `PCons`. Each construct has its own `SyntaxKind`, documented in
  spec 03.
- **Recovery.** Column-1 tokens are sync points; inside a declaration a missing token becomes
  `Missing` and skipped tokens `Error`; at most one error per declaration (verdicts only compared).
- **GLSL** is one token that gets `UNSUPPORTED_SYNTAX`; the file stays lossless.
- **Views** are one `ast::*` `Copy` wrapper per kind. Fixed children are reached from the node's
  end in O(arity); variable-length lists come only as a non-allocating reverse iterator plus a
  helper filling a caller-owned scratch `Vec` in source order; no indexed access, so walks stay
  linear on 100,000-term chains.

### Corpus (`nuni_parity corpus snapshot|solve|fetch|build|check|report`)
- **`snapshot`** commits `parity/all-packages.json`, with its date and SHA-256 in the manifest.
- **Candidates** are the newest version of each package whose `elm-version` admits 0.19.1.
- **`solve`** mirrors `Deps/Solver.hs` (newest first, backtracking, deterministic) over
  `dependencies` plus `test-dependencies`. It caches version `elm.json` files, and writes
  `parity/corpus.toml`.
- **`fetch`** verifies each zipball's SHA-1 from `endpoint.json` and extracts safely (no absolute
  paths, `..` or symlinks; top folder stripped) into `$NUNI_CACHE/corpus/src/<author>/<pkg>/<ver>/`;
  it resumes, retries with backoff, uses at most 8 connections and a generic User-Agent.
- **Staging** (M2-D1). Invariant: Elm sees exactly the solved versions, and no two Elm processes
  share a writable file. Each build gets a private `ELM_HOME`: `registry.dat` written from the
  snapshot (`Deps/Registry.hs`) plus only its solved versions, each a symlink to `src/` and
  `elm.json`, with its own `artifacts.dat` *copied* (never linked) from a store keyed by
  (package, version, direct-dependency versions), Elm's own fingerprint (`Elm/Details.hs:383`). It is written back only from a build with a cacheable
  outcome, atomically (temp file plus rename), first writer wins. Private homes make the oracle
  and the manifest agree for any valid solution; an invalid one gives `NoOfflineSolution`,
  recorded `unbuildable: solver`. Source directories that escape the checkout are rejected.
  The oracle cache key adds the solution and the snapshot hash. Oracle inputs come from
  `elm.json` and its source directories, kernel `.js` included (review-log M1 CP4 N3).
- **`build`** runs method (b) over every root's modules: at most 2 at a time under `nice`, a
  timeout scaled to module count, gate projects alone. A deterministic project-level report is
  cached; a timeout or crash is retried once alone before it is recorded; recorded exclusions
  carry the runner version and are skipped only while it matches.
- **Apps:** elm-spa-example, elm-in-elm/compiler and an elm-conduit implementation (the
  most-starred one that builds, recorded), pinned by repo and commit, with their exact
  dependencies (noredink-ui and elm-pages are corpus packages). **Exclusions:** `glsl`,
  `unbuildable[: solver]`, `oracle-crash`, `oracle-timeout`, `unfetchable`.
- **`check`** compares nuni with the cached oracle side for every included project, through a
  phase. Through Syntax, it skips the `exposing (..)` rewrite build, and a missing `.elmi` does not
  exclude a module.
- **`report`** prints the yield (included out of candidates, by reason), the module and line
  totals, and the share of unannotated top-level definitions.

### Comparison through a phase (M2-D4; amends the architecture's projection)
- Through Syntax, an oracle `blocked` or `project-error` counts as accept: Elm reports every
  bad-syntax module, and cycle members parsed.
- `excluded` stays excluded, because cycles are checked before syntax is reported
  (`Build.hs:574-585`).
- nuni `Limit` and `Internal` diagnostics from phases after `through` do not decide the
  verdict. A nuni `Internal` is still listed, and fails the run.
- The conformance runner compares each test through the last phase covered by its cited rules'
  chapters (lex, layout and grammar map to Syntax); a test with `expect-type` lines goes through
  Types. Directory tests carry their own `elm.json` (application or package, any `name`), so
  the package-only and kernel-only rules are testable; nuni takes `ParseOptions` from it.
- **Exit codes** of `corpus check` and `negative check`: 0 all match; 1 any mismatch or any nuni
  `Internal`; 2 something not comparable, or the command cannot run.

### Negative suite (`parity/negative.toml`)
elm-format's `tests/test-files` at a pinned commit (each file a one-module app at its module's
path; GLSL excluded); hand-written cases (conformance tests); 2,000 corpus mutants fixed by
`(seed, count)` per operator: delete, duplicate or swap a token, insert one from the same file,
re-indent a line by ±1–4 columns, split or join lines, insert a comment between tokens. Each
mutant is one package build with one module mutated, judged by the oracle and cached. Sanity
rule: at least 15% are rejected at Syntax by the oracle.

### Other harness pieces
**`bench parse`** loads every included corpus module into memory, then lexes and parses on one
thread (file-local interning included), reporting lines/s and MB/s as totals over total time.
**Oracle phase profile:** on noredink-ui and elm-pages, the wall time of a full build, of a
build where every module ends in a parse error, and of a rebuild; logged, not gated.

## Data layout
Tokens, the `sig` view and the 16-byte `Node` stay as in M1; `DocComment` joins `sig`;
`SyntaxKind` (u16) grows to the full set; lexer masks are per-block scratch. The phase-2 merge
share is measured against lex+parse+merge and decided at M3 (amends the Delegated table).

## Invariants & verification
- **I1–I3:** fixtures; every corpus file (skips visibly without the cache); `lex_roundtrip` and
  `parse_roundtrip_wellformed` (30 s / 60 s short, 1 h / 2 h long), the latter also running
  `analyze` under `catch_unwind`, so a sema panic fails. **I4:** `lex_simd_vs_scalar` and the
  corpus. **I5:** depth 512 and the adversarial workloads.
- **I9 (syntax):** 10,000 seeded local mutations of corpus modules (column 1 in `u16`); other declarations' syntax
  diagnostics are unchanged, modulo shifted spans.
- **Gate A (syntax):** 100% on the corpus and the negative suite. **Unicode:** the differential
  test. **Spec:** every new rule tested; `spec-coverage` passes. **Mutation fuzzing:** 30
  minutes, oracle-driven, at close; disagreements join the negative suite.

## Performance workloads
Added: `bench parse`; nesting 500 deep; one 10 MB line; a 100,000-term operator chain; 1,000
`else if` branches; a 5,000-field record; a 20,000-branch `case`. Budgets: lex and parse are O(n)
in bytes (2x to 8x scaling); lex+CST ≥ 1M lines/s. Gate: W1–W3 against their recorded results.

## Decision Log
| # | Choice | Alternatives | Why | Status |
|---|---|---|---|---|
| M2-D1 | Private per-build `ELM_HOME` with exactly the solved versions, plus an artifact store | one shared corpus home | Spike: offline Elm silently uses any staged version; shared homes race on `artifacts.dat` | OPEN |
| M2-D2 | Commit `parity/all-packages.json` | record only its hash | The registry changes daily; the solver and `registry.dat` need the snapshot | OPEN |
| M2-D3 | `ParseOptions` from `Package.name`; the loader reads `name` | a new `Project` field | No interface change; Elm decides by package name | OPEN |
| M2-D4 | Projection covers oracle `blocked`/`project-error` and later-phase nuni `Limit`/`Internal`; conformance compares through its chapters' phase | compare fully accepted projects only | Verified in `Build.hs`; the corpus needs it before M3 | OPEN |
| M2-D5 | The solver mirrors Elm's | any valid solution | Realism: the corpus builds what Elm users get; the hand-built solver tests are the only check that it matches | OPEN |
| M2-D6 | Unsupported constructs lower to `Error` plus a Names diagnostic | stop after syntax | `Options` unchanged; fuzzed for panics | OPEN |
| M2-D7 | Doc comments are significant | trivia that the parser scans | Elm treats `{-|` as syntax; amends D3 | OPEN |
| M2-D8 | Layout compares `u16` columns | `u32` plus a line-start bit | Elm's `Word16` wraps; parity on long lines | OPEN |

## Risks & mitigations
| Risk | Mitigation or decision rule |
|---|---|
| An invalid solution | `unbuildable: solver`; each one is a harness bug, fixed before Gate A. |
| About 3,500 zipballs; GitHub limits | Resumable verified fetch, 8 connections, backoff; failures are `unfetchable`. |
| Yield below 80% | Investigate the top three causes before close. |
| Layout subtleties | Layout mutants and elm-format's bad files, judged by the oracle; each disagreement becomes a conformance test. |
| An Elm bug nuni should not copy | Build the ledger then (the architecture's `parity/ledger.toml`, applied in `compare` by `id` with a count, plus the review-log M1 CP6 N3 fix). Otherwise M2 closes with no entries. |
| 1M lines/s missed | Profile at CP8; if the CST or token layout is the cause, stop and report. |

## Checkpoints
1. **Corpus:** `snapshot`, `solve`, `fetch`, private staging and the artifact store, the
   `registry.dat` writer, `build`, `report` (the unannotated share from CP5), the apps, kernel `.js` in oracle inputs, failure
   caching. Tests: the solver on hand-built registries (expectations worked by hand from Elm's
   algorithm); extraction rejects `..`, absolute paths and symlinks; offline Elm builds against a
   written `registry.dat`; a staged but unsolved newer version is not used. Accept: `corpus.toml`
   and `all-packages.json` committed, yield logged, a re-run fetches and builds nothing.
2. **Scalar lexer:** every token, reserved words, `NameSyms`, the position bit, Unicode tables
   and their test, spec 01. The same commit makes the M1 parser attach doc comments (module and
   declaration) and canon skip them, so documented declarations keep working. Accept: the corpus lexes with no Syntax diagnostics in oracle-accepted modules;
   a test per token class; I1 on the corpus.
3. **SIMD twin and fuzz:** `lex/simd.rs`, `fuzz/`. Accept: I4 on the corpus and in
   `lex_simd_vs_scalar`; both lex targets pass short budgets; unsafe has `// SAFETY:` and Miri.
4. **Module structure:** headers, imports, exposing, declarations, types, patterns, doc comment
   slots, annotation pairing, `checkEffects`, `ParseOptions`, the loader's `name`. Tests: CST
   snapshots; a conformance test per `checkEffects` and pairing rule, on elm/core and on a
   package with a port module.
5. **Expressions and layout:** every expression, `u16` layout, negation by position, spec 02 and
   03. W2 (one line past 65,536 columns) is re-recorded under `u16` layout. Accept: the corpus parses with no Syntax diagnostics in oracle-accepted modules; layout
   conformance tests pass, the column-65,536 case included.
6. **Views, driver, projection:** the views contract; canon moved onto views, with M2-D6 and the
   pairing check removed; M2-D4 and the conformance phase rule; `corpus check`; `dump cst` for
   every kind; CLI tests pin `corpus check` output and exit codes, including a projected-away
   Names-phase `Internal`. Accept: Gate A (syntax) 100% on the corpus; I2 and I3 on every corpus file; W1
   and W2 within noise.
7. **Recovery and robustness:** recovery, the I9 suite, `parse_roundtrip_wellformed` with
   `analyze`, adversarial workloads (S5). Accept: I9 holds; fuzz short budgets pass; scaling is
   linear; nesting beyond 512 gives `Limit`.
8. **Negative suite and speed:** `negative.toml`, elm-format's files, mutants and the sanity
   rule, `negative check` (CLI-tested), `bench parse`, the phase profile, the D4 rule. Accept: Gate A
   (syntax) 100% on the negative suite; sanity rule holds; `bench parse` ≥ 1M lines/s; profile
   logged.

## Amendments
- CP1: extraction mirrors Elm's `File.writePackage` (keep `src/`, `LICENSE`, `README.md`, `elm.json`; write a symlink entry as a regular file holding its target) instead of refusing symlinks: 46 packages with symlinked README or test files were refused, while Elm installs them. No link is ever created.
- CP1: a zipball whose SHA-1 differs from `endpoint.json` stays `unfetchable`: Elm refuses it too (`Details.hs:768`, `PP_BadArchiveHash`), so no 0.19.1 user can install it.
- CP1: project-level reports are cached, except titles that describe the environment (`oracle::ENVIRONMENT_TITLES`, such as PROBLEM LOADING PACKAGE LIST); a bad `elm.json` is now a cached `project-error: <title>` exclusion, not an `oracle-failure`.
- CP1: pinned projects may be packages (elm-in-elm/compiler is one), which are solved like registry packages; applications use their stated versions.
- CP2: the identifier tables are Unicode 7.0.0 (`unicode::PINNED_UCD`): GHC 8.4.3's `base`, which built elm 0.19.1, carries Unicode 7.0 tables. UCD 6.3 and 8.0 to 11.0 each differ from the oracle; 7.0.0 agrees on all 1,111,936 tested code points in all three classes. The oracle verdicts are stored as bitsets in `$NUNI_CACHE/unicode/` (not in the oracle cache: a rejected 8,192-module build reports about 10 MB).
- CP2: malformed UTF-8 (overlong forms, surrogates) never forms a name: the decoder is strict, where Elm decodes such bytes unchecked. Files with malformed UTF-8 in names stay unspecified.
- CP2: `TokenKind::is_name` was removed (no user; the lexer interns by kind).
- CP2 (review): operator characters are one token each, and the parser groups byte-adjacent ones; `.field` is no token (`.` then a lower name). The plan said one token per operator run and a `.field` token. Evidence: Elm matches `=`, `->`, `:` and `|` with `word1`/`word2` at punctuation sites, so the next character may start a term (`x=-1`, `\y->-y` and `g=.name` all compile), while its operator sites take the maximal run (`chompOps`: `a =- b` is the unknown operator `=-`, and `|.` is an operator). A context-free lexer cannot choose. The run's first token carries the run's name, for operator sites. A `--` inside a run after the punctuation words `=`, `->`, `:`, `|`, `::` or `..` starts a comment (`x =-- note`, `exposing (..-- c`, as Elm reads them at punctuation sites), and the run's first token is named by the *uncut* run (`chompOps`), so an operator site still sees Elm's operator (`1 ::-- c` is the unknown `::--`). CP5 adds the operator spec rule, rejects a reserved word after an accessor `.` (`.if`; the lexer no longer does), and adds the conformance tests `x=-1`, `\y->-y`, `g=.name`, `a =- b` and `1 ::-- c`.
- CP2 (review): hex literals follow Elm's wrapping 64-bit accumulator (`chompHex`): `0x8000000000000000` is an error, and a digit that wraps to −1 ends the literal.
- CP2 (review): the first doc comment after the header is the module's (`chompModuleDocCommentSpace`), attached to the header node.
- CP3: the SIMD twin shares the scalar lexer's state machine; what differs are the hot scans (`lex::Scan`: runs of spaces, line ends, a block comment's next interesting byte, ASCII name runs, a string's next interesting byte), done by 64-byte `std::simd` bitmasks in `lex/simd.rs` and by byte loops in `Scalar`. `lex` uses SIMD and `lex_scalar` is the oracle; I4 compares their whole output (tokens, significant view, columns, `\r` ranges, names by text, diagnostics). No `unsafe`: the source's zero padding keeps every 64-byte load in bounds. Duplicating the whole state machine would make I4 test two copies of the same token rules rather than the scans. The consequence: I4 checks only the scans, so any change to the shared state machine needs its own expected values, independent of the code (review: a string skip that stopped inside a multi-byte character changed both lexers at once; `strings_step_over_whole_characters` now pins Elm's `getCharWidth` stepping).
- CP4: the conformance runner's phase rule and directory tests (planned for CP6) came now, because CP4's grammar tests need them: a test is compared through the last of its chapters' phase, its expected rejection's phase, and Types when it states types; a directory with its own `elm.json` (any `name`) is one test, so the package-only and kernel-only rules are tested against the oracle (`tests/conformance/grammar/{package-ports,package-port-module,kernel-infix}`). The M2-D4 projection came with it: through Syntax the `exposing (..)` rewrite build is skipped, Gate B compares types only through Types, oracle `blocked`/`project-error` count as accept, and nuni `Limit`/`Internal` raised after `through` do not decide the verdict (an `Internal` is still listed).
- CP4: the loader skips `.elm` files whose path is not a module name (`nuni_elm_project::is_module_path`), as the oracle's module list does since CP1.
- CP4 (review): M2-D6 came now rather than at CP6: canon gives a Names `UNSUPPORTED` (3009) diagnostic wherever it drops a construct (imports; type, alias, port and infix declarations) or lowers one to the poison type (types with arguments, tuples, records; patterns other than a variable or `_`). Evidence: once CP4's parser accepted them, `nuni check` accepted `f : List Int -> Int` modules that Elm rejects.
- CP4 (review): canon reads the CST's new shapes (an annotation nested in its `ValueDecl`, every pattern kind as a parameter, a flat `TArrow`, `TUnit`); its pairing check is gone, since the parser owns `chompMatchingName`.
- CP4 (review): elm/core's effect modules are checked against the oracle once expressions parse (CP5/CP6): Elm runs `checkEffects` only on a module that parsed, and every elm/core module still has expressions beyond the M1 subset. CP4 checks that every elm/core header and infix declaration parses cleanly as a kernel package (`corpus_lex`), and tests the kernel `checkEffects` branches with `elm/…`-named directory tests.
- CP4 (review): the loader (and the corpus) decide module paths with `nuni_syntax::unicode::is_upper_name` (elm 0.19.1's Unicode 7 tables), so `nuni_elm_project` now depends on `nuni_syntax` (crate graph widened).
- CP5: the layout is Elm's indent model on the `u16` column (`continues` = column past the indent and past 1; a boundary is column 1). The first token of a `case` branch or `let` definition is exempt from the indent check, since its alignment was checked (Elm's `withIndent` then `checkAligned`). A `case` or `let` block ends at an aligned token that starts no pattern (`chompCaseEnd`), found by graphicsvg's `)` aligned with its branches.
- CP5: under the column wrap, W2's single line reaches column 1 every 65,536 columns, so W2 now fails in Syntax (as in Elm) and is re-recorded as a Syntax workload (perf log).
- CP5: `corpus_lex` also asserts the converse: every module the oracle rejects in Syntax (32) is rejected by nuni's parser or its header checks. elm/core's effect modules now parse, so `checkEffects` on them is covered by the no-Syntax-diagnostic check.
- CP5: fuzzing is unchanged (the lexer did not change); the parser fuzz target is CP7's.
- CP6: `corpus check` goes through Names at most: `corpus build` caches only the pristine builds, so the corpus has no typed oracle side (through Types, it refuses with exit 2). It reuses `run`'s comparison (`run::compare_project`, split out of `run_project`). The CLI test's Names-phase `Internal` comes from a harness hook, `NUNI_PARITY_INJECT_INTERNAL=<module>`, which adds the diagnostic a panic in analysis gives.
- CP6: `dump cst` is tested on every kind except `InfixDecl`, which only a kernel package parses (`dump` reads a lone file as an application); `cst_shapes` covers it. `SyntaxTree::children` (a `Vec`, source order) stays for `dump`, tests and the harness; canon uses only the views.
- CP7: I5's CST depth is enforced exactly (CP5 review N2; CP7 review B1). The parser's counter covers nested expressions, patterns, types, parameters and each field access (`r.a.b` wraps iteratively), which bounds the stack and keeps the tree within a few nodes per counted level; then one pass over the postorder array measures each top-level item's height, and an item deeper than 512 nodes (root included) gets `Limit`. Tested on twelve shapes, wrappers (`ECall`, `ENegate`, `EAccess`, `PCtor`, `TCon`) included: no tree without `Limit` is deeper than 512, and the limit fires only within 8 levels of it. 500-deep parentheses (S5) are 503 deep.
- CP7: I9 also compares the other items' trees (kind, first significant token, end, size), since a recovery that swallows an error-free item changes no diagnostic. Items are keyed by their first significant token: a mutation at the end of a declaration hands its trailing trivia to the next item. A diagnostic at the first token after the declaration (or at the end of the file) belongs to it: Elm and nuni report a construct the next item cuts off there.
- CP7: `parse_roundtrip_wellformed` runs the whole driver (so `analyze` too) on each input, with the first byte choosing kernel/package options; libFuzzer's panic hook makes any panic a crash, and an `Internal` diagnostic fails too.
- CP7: S5 found `LineIndex::elm_position` quadratic on long lines (diagnostics × line length); it now keeps Elm-column checkpoints every 4,096 bytes of a longer line (perf log).
- CP8: `parity/negative.toml` is TOML with `elm_format = { repo, commit }` and one `{ operator, seed, count }` per mutant operator (2,000 mutants: 286 or 285 each); elm-format is pinned at `e7e5da3` (170 `.elm` files under `tests/test-files`, fetched once as a GitHub zipball; each placed at the path its header names, read with the lexer). Mutants come from corpus packages of at most 30 modules (each mutant is a whole package build), from modules the oracle accepted; the conformance tests join the suite through Syntax. A failed sanity rule exits 2 (the suite cannot judge), like anything not comparable. `negative check`'s CLI test uses a scratch repository with two conformance tests: building mutants needs the fetched corpus, which the real run and the operators' unit tests cover.
- CP8: the oracle phase profile is `bench oracle-phases <member>…`: Elm in a kept work directory (so the second run is the rebuild), the parse-error variant appending a column-1 `)` to every module.
- CP8: D4 is decided: lexing is 83% of lex+parse on the corpus (`bench parse`), far above the rule's 15%, so the SIMD lexer stays (perf log).
- CP8: the negative suite found two divergences, both fixed or scoped. (1) `(..)` is an operator to Elm's `Symbol.operator` in exposing lists too (a mutant `exposing (A, (..))`): `paren_operator` accepts it, canon reports exposed operators as unsupported (M2-D6), and two conformance tests expect `reject names`. (2) Elm 0.19.1 never parses a local module named like a dependency's module (elm-format's 0.18 `Basics.elm`; checked by hand with a garbage `src/List.elm`, exit 0): `crawlModule` makes it an ambiguous import, so as a root it gets no error, and an importer gets `AMBIGUOUS IMPORT`. nuni loads no dependencies until M3, so the suite excludes such cases (reported); M3 mirrors the rule. The harness gained the title `MISSING COLON?` (Syntax) and checks header types only through Types.

## Review history
- Round 1 (4 lenses): 17 blockers, 11 distinct, all fixed; 2 cuts. Doc comments significant; 14
  reserved words; `u16` layout; private per-build `ELM_HOME` and kernel `.js` (both spiked); the
  loader reads `name`; the parser owns pairing and `checkEffects`; linear views; failure caching.
- Round 2: 6 new blockers, fixed: `.field` tokens; adjacency per Elm site; artifact copy-back.
- Closing check: 3 blockers, fixed: `(` by position; directory conformance tests; exit codes.
- blueprint final

## Oracle cache and corpus manifest (moved from the architecture plan, M4)
#### Oracle cache (persisted, outside git)
- **Address.** Content-addressed: `$NUNI_CACHE/oracle/<sha12-of-binary>/<sha12-of-input>/`, with `NUNI_CACHE` defaulting to `~/.cache/nuni`. The input hash covers the exact input tree (sources, the generated `elm.json`), the variant (`pristine`, `rewrite-exposing`, `stripped-annotations`, `stripped-rewrite`), and the invocation: arguments, the module list, the verdict method and the runner version. This covers corpus projects, conformance tests, negative cases and mutants alike.
- **Contents.** Raw oracle output: exit status, `--report=json`, and the `.elmi` and `.elmo` bytes. Parity records are derived on read by the current decoder, normalizer and ledger, so a change to any of them never serves stale results.
- **Writes** are atomic (a temporary directory, then rename). Only runs that produced a verdict are cached.

#### Corpus manifest (committed: `parity/corpus.toml`)
- The registry snapshot date, with the SHA-256 of `/all-packages`.
- Per package: name, version, the zipball SHA-1 from `endpoint.json`, and the exact dependency versions the harness solver chose (newest first, backtracking, deterministic).
- Per app: repo, commit, and source directories.
- Exclusions, each with a reason: `glsl`, `oracle-crash`, `oracle-timeout`, `unbuildable` or `unfetchable`.
- The registry snapshot itself is committed (`parity/all-packages.json`).
- Sources are fetched to `$NUNI_CACHE/corpus/src/<author>/<pkg>/<ver>/` and never committed. Extraction rejects absolute paths, `..` and symlinks.
