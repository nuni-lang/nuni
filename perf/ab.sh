#!/bin/bash
# Usage: ab.sh OLD_NUNI NEW_NUNI OUT workload... — per workload, the median of 15 runs (after 2
# warm-ups) of OLD and NEW through Types, and of NEW through Main: one line each, with the
# load average at the time. A/B under one load, so machine drift does not read as a change.
OLD=$1 NEW=$2 OUT=$3; shift 3; W=target/perf/workloads; J=target/perf/ab.json
for w in "$@"; do
  hyperfine -N -w 2 -r 15 --style none --export-json $J -i \
    "$OLD check $W/$w --through types" "$NEW check $W/$w --through types" \
    "$NEW check $W/$w --through main" >/dev/null 2>&1
  python3 - "$w" "$J" >> "$OUT" <<'PY'
import json, os, statistics as s, sys
r=json.load(open(sys.argv[2]))['results']
t=[[m['time_wall_clock']['value'] for m in x['measurements']] for x in r]
m=[s.median(x)*1000 for x in t]; sp=[100*s.stdev(x)/s.median(x) for x in t]
print(f"{sys.argv[1]:24} m4 {m[0]:8.2f}  m5 {m[1]:8.2f} ({100*(m[1]/m[0]-1):+5.1f}%)  m5-main {m[2]:8.2f} ({100*(m[2]/m[0]-1):+5.1f}%)  spread {max(sp):4.1f}%  load {os.getloadavg()[0]:.1f}")
PY
done
