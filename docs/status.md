# Status — 2026-11-27
Milestone: 4 types and the typed IR       Phase: work (checkpoint 6 of 8, in progress)
Done: M4 plan final; CP1–CP5 approved. CP6 so far: rewrite-exposing, stripped-annotations and
  stripped-rewrite corpus builds (all cached; D12 per-module fallback); Gate B on the corpus
  0 mismatches (13,927 modules match); stripped corpus 0 mismatches (11,059 match), 82
  members not compared because elm 0.19.1 crashes on them (70 `Map.!`, 9 vector index, 3
  isGeneric); the ledger rule ill-typed-recursive-group (elm/compiler#2274) in the corpus
  check; M4-D3 decided: stripping removes `let` annotations too.
Now (resume here): ledger the 82 stripped-build Elm crashes (an `exclude` entry with a
  reproducing test); then full suite, conformance, negative check, fuzz; plan amendment for
  CP6; commit as `checkpoint: typed oracle builds and Gate B`; checkpoint review.
Waiting on user: nothing
Open items: review-log CP3 N2, CP4 N1 (guard optimize); CP5 round 2 N2 (CP7 I9)
Next: CP7 negative suite (types stratum), I9, determinism
