# Status — 2026-11-29
Milestone: 5 exhaustiveness, `main`, recovery       Phase: close
Done: CP1-CP8 (..dc6a1d0), cleanup (..c5a0a82), guard optimize (..eeaf177): hasher fix
  (case-str-20000 -53%), linear reach for rows of anything, per-pattern head table (-8%);
  gate green (59 binaries; corpus, stripped, negative, conformance 0 mismatches).
Now: acceptance tester; then long fuzz (lex 1 h x2, parse 2 h, analyze 2 h), mutation fuzzing
  30 min, re-plants, every workload against its result.
Waiting on user: nothing
Open items: review-log CP2 N2, CP5 N1, CP6 N1/N4/N5/N6, CP7 drop path; perf deferred O1-O3;
  debug-build elmo stack overflow (pre-existing)
Next: tag milestone-5; M6 plan (speed and memory gates)
