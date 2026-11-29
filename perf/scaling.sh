#!/bin/bash
# Usage: perf/scaling.sh [NUNI]   (run under the memory cap, from the repository root)
# The architecture's adversarial workloads (plan M6, Invariants: adversarial), each through a
# named generator in perf/gen at four sizes, every size parameter doubled together: total
# instructions (callgrind) may grow at most 2.3x per doubling. Also: the cost per importer of
# a 1,000-importer project may not grow by more than 10% when only the interface doubles, and
# the exponential let-polymorphism workloads end in `limit` (I5). Prints one line per check;
# exits 1 if any fails. `rec-imported-poly` and `mm-types` are excluded: their cost is fields
# x uses by design, bounded by the per-use budget, not by growth.
N=${1:-target/release/nuni}; W=target/perf/workloads; fail=0
ir() { valgrind --tool=callgrind --callgrind-out-file=/dev/null "$N" check "$W/$1" 2>&1 >/dev/null \
  | sed -n 's/.*Collected : \([0-9]*\).*/\1/p'; }
# The verdicts a workload gets, as a set (`ok limit`, ...): a family keeps one shape at every
# size, so a crash or an early failure at one size is caught, not measured. Exit 0 or 1 only.
shape() { local out code; out=$("$N" check "$W/$1" 2>/dev/null); code=$?
  [ $code -le 1 ] || { echo "exit-$code"; return; }
  printf '%s\n' "$out" | sed -n 's/^[^ ]*: //p' | sort -u | tr '\n' ' '; }
family() {  # NAME SIZE...: the workloads NAME-SIZE, in doubling order
  local name=$1; shift; local prev="" line="$name" first=""
  for s in "$@"; do
    local sh; sh=$(shape "$name-$s")
    if [ -z "$first" ]; then first=$sh; line="$line [$sh]"
    elif [ "$sh" != "$first" ]; then echo "FAIL $name-$s: verdicts [$sh], not [$first]"; fail=1; return; fi
    case "$sh" in exit-*) echo "FAIL $name-$s: $sh"; fail=1; return;; esac
    local n; n=$(ir "$name-$s")
    if [ -z "$n" ]; then echo "FAIL $name-$s: no measurement"; fail=1; return; fi
    if [ -n "$prev" ]; then
      local r; r=$(python3 -c "print(f'{$n/$prev:.2f}')")
      line="$line $s ${n} (x$r)"
      if python3 -c "import sys; sys.exit(0 if $n/$prev <= 2.3 else 1)"; then :; else fail=1; line="$line OVER"; fi
    else line="$line $s ${n}"; fi
    prev=$n
  done
  echo "$line"
}
K="1x 2x 4x 8x"
family s5-nest $K          # nesting 500 deep
family s5-line $K          # one line of 10 MB at 8x
family w3-chain 2000 4000 8000 16000   # x_k = \_ -> x_(k-1): chained lambdas (W3)
family listchain $K        # 100,000 definitions at 8x, each wrapping the last in List
family s5-chain $K         # an operator chain of 100,000 terms at 1x
family s5-elseif $K        # 1,000 else-if branches at 1x
family s5-record $K        # a record of 5,000 fields at 1x
family rec-imported-closed $K   # an imported 5,000-field alias unified 1,000 times at 1x
family rec-imported-ext $K
family s5-case $K          # a case of 20,000 branches at 1x
family chain10k $K         # 10,000 modules in a chain at 8x
family importers $K        # 1,000 importers of a 10,000-value module at 8x
# Per importer, only the interface doubling (1,000 importers throughout).
prev=""; line="per-importer"
for k in $K; do
  t=$(ir "importers-iface-$k"); b=$(ir "big-alone-$k")
  per=$(python3 -c "print(($t - $b) / 1000)")
  if [ -n "$prev" ]; then
    r=$(python3 -c "print(f'{$per/$prev:.3f}')"); line="$line $k ${per%.*} (x$r)"
    python3 -c "import sys; sys.exit(0 if $per/$prev <= 1.10 else 1)" || { fail=1; line="$line OVER"; }
  else line="$line $k ${per%.*}"; fi
  prev=$per
done
echo "$line"
for w in poly-dag-20 let-double-20; do
  if "$N" check "$W/$w" 2>/dev/null | grep -q ": limit$"; then echo "$w: limit, as I5 allows"
  else echo "FAIL $w: no limit"; fail=1; fi
done
exit $fail
