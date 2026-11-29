# Status — 2026-11-29
Milestone: 6 speed and memory gates             Phase: work (checkpoint 5 of 6)
Done: CP1-CP4 approved; CP5: four kept changes. bench: noredink-ui 8.7x, elm-pages 8.2x,
  mega 18.1x (CP3: 4.9x, 5.0x, 10.9x); memory 15-30x below every release.
Now: stopped for a decision (see the report): the next lever, overlapping analysis with
  parsing, changes D8 (the deterministic interner) and the concurrency model.
Waiting on user: go-ahead for the overlap redesign, and how to treat elm-pages if it ends
  short of 10x (its chain has one 8 ms module).
Open items: a stale ~/.cache/nuni/bench/work/noredink-ui from the first setup (unused)
Next: on a go-ahead, the overlap as its own checkpoint inside CP5
