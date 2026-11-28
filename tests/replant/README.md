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
