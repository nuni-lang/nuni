#!/usr/bin/env python3
"""Measure timer delivery and the idle cost of two possible scheduler checks.

Run from the repo with python3 bench/fairness/run.py target/gate/nuni [runs].
The checks are experiments in generated C only. Neither switches fibers.
"""
import os
import re
import statistics
import subprocess
import sys
import time
from pathlib import Path

root = Path(__file__).resolve().parents[2]
out = root / "target" / "fairness"
out.mkdir(parents=True, exist_ok=True)
compiler = Path(sys.argv[1]).resolve()
runs = int(sys.argv[2]) if len(sys.argv) > 2 else 9


def build(source):
    binary = out / source.stem
    subprocess.run([compiler, "build", "--release", source, "-o", binary], cwd=out, check=True)
    return binary


def timer():
    binary = build(root / "bench/fairness/Main.nuni")
    samples = {0: [], 20000000: [], 50000: []}
    answers = set()
    for _ in range(runs):
        for chunk in samples:
            n = 20000000 if chunk else 0
            output = subprocess.check_output([binary, str(n), str(chunk or 1)])
            first, end, answer = output.splitlines()
            samples[chunk].append((float(first), float(end)))
            if n:
                answers.add(answer)
    assert len(answers) == 1
    for chunk, values in samples.items():
        first, end = zip(*values)
        print(f"chunk {chunk:8}: timer {statistics.median(first):7.3f} ms, total {statistics.median(end):7.3f} ms")


# Model a thread-local countdown and a flag a signal handler could set.
# A compiler barrier keeps the cold path observable without calling the scheduler.
prologue = """
static _Thread_local unsigned budget = 4096;
static _Thread_local volatile int requested;
"""
checks = {
    "budget": 'if (!--budget) { budget = 4096; __asm__ volatile("" ::: "memory"); }',
    "flag": 'if (requested) { requested = 0; __asm__ volatile("" ::: "memory"); }',
}
flags = """-O2 -falign-loops=32 -std=c11 -pthread -fstack-clash-protection
-fno-strict-aliasing -ffp-contract=off -Wno-free-nonheap-object -fno-ipa-vrp""".split()


def variants(source):
    plain = build(source)
    project = source.parent.parent if source.parent.name == "src" else out
    code = (project / ".nuni/Main.c").read_text()
    binaries = [plain]
    for name, check in checks.items():
        # Entry of each nuni function, including jumps to loop headers.
        patched, count = re.subn(r"^(?:f[0-9]+)?b0:;$", lambda m: m[0] + " " + check, code, flags=re.M)
        assert count > 0
        path = plain.with_suffix("." + name)
        src = plain.with_suffix("." + name + ".c")
        src.write_text(prologue + patched)
        subprocess.run([os.getenv("NUNI_CC", "cc"), *flags, src, "-o", path, "-lm"], check=True)
        binaries.append(path)
    return binaries


def compare(source, args=(), stdin=None):
    binaries = variants(source)
    samples = {path: [] for path in binaries}
    answers = set()
    for i in range(runs):
        for path in binaries[i % 3:] + binaries[:i % 3]:
            if stdin:
                stdin.seek(0)
            start = time.perf_counter()
            answer = subprocess.check_output([path, *args], stdin=stdin)
            samples[path].append(1000 * (time.perf_counter() - start))
            answers.add(answer)
    assert len(answers) == 1
    times = [statistics.median(s) for s in samples.values()]
    print(f"{source.stem:12}", *(f"{t:8.3f}" for t in times), flush=True)
    return [t / times[0] for t in times]


timer()
print("median ms       plain   budget     flag")
ratios = [compare(source) for source in sorted((root / "bench/programs").glob("*.nuni"))]
print("geomean     ", *(f"{statistics.geometric_mean(r):8.3f}" for r in zip(*ratios)))

# If bench/compiler/run.py has prepared its standard workload, measure it too.
workload = root / "target/bench/compiler/source"
if workload.exists():
    with workload.open("rb") as stdin:
        compare(root / "bench/compiler/nuni/src/Main.nuni", ["--stdin"], stdin)
