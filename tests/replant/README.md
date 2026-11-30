# Re-plants

Each `<ref>.patch` reintroduces one fixed frontend bug (architecture: Conformance tests,
"Re-plants"); `<ref>` is the review finding (`M4-CP8-R2-B1`: milestone 4, checkpoint 8, round
2, blocker 1; `F` for a bug found during a round, `N` for a note that was a bug). Its first
lines name the test that must then fail and say what the bug was. `check.sh` applies each patch to a worktree of `HEAD` and runs its test;
every milestone close runs it, and refreshes a patch that no longer applies. Run it under the
memory cap (CLAUDE.md):

```sh
systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0 timeout 9000 \
  nice -n 19 ionice -c 3 tests/replant/check.sh
```

## Milestone 4 bugs without a patch
- M4-CP2-R1-B2 (constructor arguments through aliases and records poisoned): the code it lived
  in was replaced when CP4 and CP5 typed those arguments; its tests carry `regress:`.
- M4-CP4-R1-B1 (an alias expansion shared module-wide leaked a failure): annotation arrows and
  tuples became ground nodes; a reintroduction is no longer one site. Its test carries
  `regress:`.
- M4-CP4-R1-B2 (a failure against a ground node left the private side under it): the same
  structural bug as M4-CP5-R1-B3 and M4-CP7-R1-N2 (a private class linked under a shared
  node), whose patches plant it.
- M4-CP5-R3-B4 (`stays_generic` without visit marks, exponential on a shared alias): no test
  reaches it any more, so it has neither a patch nor a `regress:` tag. Since CP4 a
  variable-free shared alias is ground, so the walk stops at once, and one with a variable is
  generic at its first leaf. Open: a test that walks a
  non-ground shared type to its end, or the marks shown unneeded.
- M4-CP3-R1-B2 (a top-level body's scope missing its group's unannotated members, in
  recheck): covered by the same test as M4-CP3-R1-B3; no patch yet.
- M4-CP8-R1-B1 and B2 (recursion on operator chains, arrow and `::` chains): undoing an
  iterative walk is not a minimal patch; their driver tests carry `regress:`.
- M4-CP4-R1-N3 (record literal and update fields constrained in source, not name, order):
  it changes only which field a mismatch is reported at, a metric (regions are frozen only
  where nuni and Elm agree); `types/record-field-order.elm` pins the related shared-field
  order.
- Not bugs in behavior: M4-CP2-R1-B3 (an I6 test per form), M4-CP2-R1-B4 (kernel references
  lacked a test and a spec rule), M4-CP1 N4/N5, M4-CP3-R1-N1 (a ledger entry), M4-CP4-R1-N2
  and N4 (Elm accidents, logged).
- Performance bugs (CP4-R1-B3, the guard pass) and harness bugs are out of scope.

Since M5 CP6 an annotated body is checked against its annotation as it is walked, so
`types/infinite-through-structure.elm` meets a mismatch before the cycle: M4-CP8-R1-F1 is judged
by `types/infinite-through-link-unannotated.elm`, where the cycle is the occurs check's (the
annotated test keeps its verdict and region, without the tag). M5 CP6
also refreshed M4-CP3-R1-B1 and M4-CP8-R2-B1 (their code moved).

## Milestones 1-3 bugs (`regress: <fixing commit>`)
Frontend bugs whose effect is a verdict, type or digest, each with the test that reproduces
it (conformance tests carry `-- regress:`, Rust tests `// regress:`):
- 83c4944: a tab in a block comment accepted (`lex/tab-in-block-comment.elm`); the first
  declaration not checked for column 1 (`the_first_declaration_must_start_at_column_1`);
  tree walks of shared types, exponential (`types_shared_by_unification_are_walked_once`).
- 42181de: a header without declarations accepted (`grammar/header-only-imports.elm`).
- addf1da: a headerless source-directory module accepted (`grammar/module-header-missing.elm`).
- ea1d415: a file that is not UTF-8, and a malformed lead byte swallowing the next token
  (`a_file_that_is_not_utf8_gets_one_diagnostic_and_bad_bytes_stand_alone`).
- 4ad9d25: hex literals not wrapping as Elm's accumulator (`lex/number-hex-largest.elm`,
  `lex/number-hex-overflow.elm`); an invalid character's token (`lex/invalid-character.elm`);
  the module's doc comment (`lex/doc-comment-module-and-declaration.elm`).
- c63b718: `--` after `..`, and `::--` as one operator (`lex/comment-after-dotdot.elm`,
  `grammar/expr-operator-with-comment-chars.elm`).
- b1d4bce: a column-1 `:` or `|` taken as an annotation or an extension
  (`grammar/annotation-colon-at-column-1.elm`, `grammar/record-bar-at-column-1.elm`).
- 649ffa6: a negated argument, `(` at a wrapped column and `(..)` in an expression decided by
  fall-backs Elm does not take (`grammar/expr-negated-argument-needs-term.elm`,
  `layout/column-wrap-unit.elm`, `grammar/expr-dot-dot-reference.elm`,
  `a_negated_argument_is_decided_by_position`).
- e9a9db7: `(..)` taken as an exposed operator, the same mistake in exposing lists
  (`grammar/header-exposes-dot-dot-operator.elm`, `grammar/import-exposes-dot-dot-operator.elm`).
- 30d68ab: a dot between operands not always an accessor (`a .| b` accepted;
  `grammar/expr-dot-operator.elm`).
- aa48e73: a string's scan stopping inside a UTF-8 character, moving token boundaries
  (`strings_step_over_whole_characters`); since ea1d415 such a file is rejected as not UTF-8
  first, so the token effect no longer reaches a verdict.
- d7c82f0: the depth limit enforced on the recursion, not the tree (`grammar/nesting-limit.elm`).
- fa444c7: a module's own operators out of scope, infix associativity
  (`names/own-operator`, `names/operator-non-associative.elm`).
- 0c05508: an interface's `by_name` listing unexposed values (`names/qualified-unexposed`).
- 6988ec8: `--through syntax` judged by the import graph (`check_through_a_phase`).
- ce73ad6: a module a dependency shadows, and elm.json's required dependencies
  (`imports/shadowed`, `check_explains_a_module_a_dependency_shadows`,
  `check_needs_elm_json_in_an_application`).

Without a test, and why: 83c4944's `\r` in single-line strings and 27a00f6 (positions and
speed: no verdict); 83c4944's sharing-preserving instantiation (speed); 4ad9d25's bad escape
stopping before a newline (recovery after a syntax error: the verdict is Syntax either
way); 83c4944's `FILE_TOO_LARGE` and b1d4bce's `UNSUPPORTED` (features, and the second's
constructs all exist since M4); the kernel-import rules (reviewed into place,
no fixing commit; `imports/kernel-in-application.elm`); 63c9d49, 32b7593, c32dfb0, 0edaf43,
99c14c6, b8d4541, fc112db, 4b06678, 47cc00f, d36d36b, 670584f, 2e2d5d0 (the harness and the
CLI's usage, out of scope). The sweep: every commit up to `milestone-3` whose subject or body
says it fixed or found a bug.

## Milestone 5
Patches: M5-CP2-R1-B1, M5-CP2-R1-N4, M5-CP3-F1, M5-CP3-F1-bit, M5-CP4-R1-B1. M5-CP3-F1 has two:
the pruning has two mechanisms (demotion, and the relevance bit), and each alone, removed,
brings the bug back (the bit's patch was added at the close, when only the corpus caught
it). Without a patch:
- M5-CP4-R1-N3 (only the first `main` checked): recovery output only, the verdict is the
  same; its unit test carries `regress:`.
- M5-CP6-R1-B1 and B2 (a message printing one merged type twice; messages growing with
  occurrences times type size): message text, not a verdict, type or digest; their tests
  carry `regress:`.
- M5-CP3 (a per-head `erroneous` walk, quadratic) and M5-CP6-R1-N6: performance.
- Not bugs in behavior: M5-CP1-R1-B1 (layout), M5-CP3-R1-B1 and M5-CP5-R1-N1 (tests that
  could not fail), the annotated `main` errors a line early (CP4; a position, a metric).
- Harness bugs (M5-CP7-R1-B1, the CP4 `facts` panic) are out of scope.

## Black-box tests (E1)
Since E1 a re-plant's test goes through nuni's public interface where one can fail on it, so the
elegance milestones can rework the internals the old tests reached into:
M5-CP2-R1-B1, M5-CP3-F1, M5-CP3-F1-bit and M5-CP4-R1-B1 are judged by
`crates/nuni_suite/tests/regressions.rs` (`nuni_driver::check` on source text). Two keep a test
of an internal interface, because no output shows their bug:
- M5-CP2-R1-N4 (an indented first token's leftovers not flagged): it changes only a node's
  `ERRORED` flag, which neither diagnostics nor `dump cst` show; its `nuni_syntax` views test
  stays (`regressions.rs` keeps a recovery test of the same input that passes either way).
- M4-CP3-R1-B3 (recheck missing an under-generalized `let` local): correct inference never
  produces that typed IR, so only a corrupted one reaches it; its test uses `nuni_recheck`'s
  public API, the trusted checker's contract.

## E2 (elegance)
Not fixed bugs but guards the pool rework must keep: `E2-stop-guard-crawl` and
`E2-stop-guard-analyze` each run one pool's workers without the shared stop guard, so a panic
outside a job hangs the others; each pool's never-hang test in `robustness.rs` must fail
(the checker's 15-minute timeout, or the test's own 60 s one).
`E2-purity` makes analysis read what every module of the check interned (the interner's size,
in a limit's message) rather than only its imports' names; `nuni_suite`'s purity test, which
analyzes each module again over its own imports only, must fail.
