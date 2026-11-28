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
CARGO_PROFILE_RELEASE_DEBUG=true RUSTFLAGS="-C force-frame-pointers=yes" \
  cargo build --release --target-dir target/perf --bin nuni
bash perf/bench.sh w1-typical-8000 s5-chain-8x      # median and spread per workload
```

What each workload measures, and every recorded result, is in `docs/perf-log.md`.
