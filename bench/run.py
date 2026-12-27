#!/usr/bin/env python3
"""Runs every benchmark: bench/run.py NUNI [RUNS] [NAME...]

For each program: the best and the median time and the peak memory of nuni's binary and of the
Rust version, whose output must be the same. Binaries go to target/bench."""
import os, statistics, subprocess, sys, time

root = os.path.dirname(os.path.abspath(__file__))
out = os.path.join(root, "..", "target", "bench")


def measure(binary, runs):
    peak = subprocess.run([os.path.join(out, "peak"), binary], capture_output=True)
    times = []
    for _ in range(runs):
        start = time.perf_counter()
        p = subprocess.run([binary], stdout=subprocess.PIPE)
        times.append(time.perf_counter() - start)
        if p.returncode != 0:
            sys.exit(f"{binary}: exit status {p.returncode}")
    return min(times), statistics.median(times), int(peak.stderr) / 1024, p.stdout


def main():
    nuni, runs, names = os.path.abspath(sys.argv[1]), int((sys.argv + ["5"])[2] if len(sys.argv) > 2 else 5), sys.argv[3:]
    names = names or sorted(f.removesuffix(".nuni") for f in os.listdir(os.path.join(root, "programs")))
    os.makedirs(out, exist_ok=True)
    subprocess.run(["cc", "-O2", os.path.join(root, "peak.c"), "-o", os.path.join(out, "peak")], check=True)
    print(f"load {os.getloadavg()[0]:.1f}; {runs} runs: best (median) seconds, peak MB")
    print(f"{'':10}{'nuni':>18}{'MB':>6}{'rust':>18}{'MB':>6}{'time':>8}{'memory':>8}")
    total = 1.0
    for name in names:
        mine, theirs = os.path.join(out, name), os.path.join(out, name + ".rust")
        subprocess.run([nuni, "build", "--release", os.path.join(root, "programs", name + ".nuni"), "-o", mine], check=True, cwd=out)
        source = os.path.join(root, "rust", name + ".rs")
        if not os.path.exists(theirs) or os.path.getmtime(theirs) < os.path.getmtime(source):
            subprocess.run(["rustc", "-O", "--edition=2021", source, "-o", theirs], check=True)
        a, b = measure(mine, runs), measure(theirs, runs)
        if a[3] != b[3]:
            print(f"{name}: nuni printed {a[3][:80]!r}, Rust {b[3][:80]!r}")
        total *= a[0] / b[0]
        print(f"{name:10}{a[0]:10.3f} ({a[1]:.3f}){a[2]:6.0f}{b[0]:10.3f} ({b[1]:.3f}){b[2]:6.0f}{a[0] / b[0]:7.1f}x{a[2] / b[2]:7.1f}x")
    print(f"time against Rust, geometric mean: {total ** (1 / len(names)):.2f}x")


main()
