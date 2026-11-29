# Performance workloads

Generated, not committed (they are large). From the repository root:

```sh
W=target/perf/workloads; mkdir -p $W
python3 perf/gen/wgen.py $W                          # W1 typical, W2 long line, W3 chain
python3 perf/gen/s5gen.py $W                         # S5 adversarial shapes (needs W1 first)
python3 perf/gen/recgen.py $W                         # M4 record workloads (5,000-field alias)
python3 perf/gen/letgen.py $W $W/w1-typical-1000/elm.json   # M4 let-polymorphism DAGs
python3 perf/gen/rowgen.py $W $W/w1-typical-1000/elm.json   # M4 rows grown by field access
for g in mmgen biggen bothgen; do                    # multi-module (milestone 3 guard)
  python3 perf/gen/$g.py $W $W/w1-typical-1000/elm.json
done
python3 perf/gen/patgen.py $W $W/w1-typical-1000/elm.json   # M5 pattern workloads
python3 perf/gen/scalegen.py $W $W/w1-typical-1000/elm.json # M6: module chain, importers
CARGO_PROFILE_RELEASE_DEBUG=true RUSTFLAGS="-C force-frame-pointers=yes" \
  cargo build --release --target-dir target/perf --bin nuni
bash perf/bench.sh w1-typical-8000 s5-chain-8x      # median and spread per workload
```

`bash perf/ab.sh OLD NEW OUT workload...` compares two builds under one load.
`bash perf/scaling.sh` checks the architecture's adversarial workloads by instruction counts
(at most 2.3x per doubling; run it under the memory cap).

## Timing trace
`NUNI_TIMINGS=1 nuni check DIR` prints, on stderr, one line per phase:
`timing NAME wall=MICROSECONDS busy=MICROSECONDS threads=N`. The names, in order: `load` (the
CLI reading the project and its packages), `parse` (phase 1 with discovery), `resolve`
(phase 2), `analyze` (phase 3), `finish` (the driver's results), `output` (the CLI printing),
and `total` (since `main` started). `busy` sums the time workers spent in the phase's jobs;
`threads` is how many ran them. The CLI's own lines report `busy` = `wall`, one thread. The
time outside `main` (start-up, exit) is `bench`'s median minus `total`.

What each workload measures, and every recorded result, is in `docs/perf-log.md`.
