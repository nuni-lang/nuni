#!/bin/bash
# Usage: bench.sh <workload>... — median and spread of `nuni check` over 15 runs each.
N=target/perf/release/nuni; W=target/perf/workloads; J=target/perf/h.json
for w in "$@"; do
  hyperfine -N -w 2 -r 15 --style none --export-json $J -i "$N check $W/$w --through main" >/dev/null 2>&1
  python3 - "$w" "$J" <<'PY'
import json, statistics as s, sys
t=[m['time_wall_clock']['value'] for m in json.load(open(sys.argv[2]))['results'][0]['measurements']]
m=s.median(t); print(f"{sys.argv[1]:22} median {m*1000:8.2f} ms  spread {100*s.stdev(t)/m:4.1f}%")
PY
done
