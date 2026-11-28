# Status — 2026-11-28
Milestone: 4 types and the typed IR       Phase: done (tag `milestone-4`)
Done: M4 CP1–CP10 approved; guard optimize; close fuzzing at the long budgets (nothing found);
  acceptance test: rejected on an annotated self-recursion Elm rejects (fixed, `M4-ACC-F1`),
  then the gate passed (corpus 13,927 / stripped 10,916 match, conformance 282, 12 re-plants).
Next: M5 plan (exhaustiveness, `main`, recovery), with the `nuni_sema` split (architecture M5)
  and the acceptance carry-overs (review-log "M4 acceptance test": error positions, messages).
Waiting on user: cleanup direction question D1 (a shared `let`-group helper; docs/cleanup-log.md)
Open items: deferred-to-full-pass list in docs/perf-log.md; the after-parity direction and
  backlog in docs/after-parity.md
