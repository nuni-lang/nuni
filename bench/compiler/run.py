#!/usr/bin/env python3
"""A compiler for a small language (LANGUAGE.md) in nuni, Rust and Go: bench/compiler/run.py NUNI [RUNS]

Each compiles the same 28,000 lines from standard input to the same bytecode. For each: the best
and the median time, in turns, and the peak memory. Go is left out if neither $GO nor `go` is there."""
import os, shutil, statistics, subprocess, sys, time

root = os.path.dirname(os.path.abspath(__file__))
target = os.path.join(root, "..", "..", "target", "bench")
out = os.path.join(target, "compiler")


def main():
    nuni, runs = os.path.abspath(sys.argv[1]), int(sys.argv[2]) if len(sys.argv) > 2 else 15
    os.makedirs(out, exist_ok=True)
    peak, go = os.path.join(target, "peak"), os.environ.get("GO") or shutil.which("go")
    build = lambda command, where: subprocess.run(command, check=True, cwd=where)
    build(["cc", "-O2", os.path.join(root, "..", "peak.c"), "-o", peak], root)
    build([nuni, "build", "--release", os.path.join(root, "nuni", "src", "Main.nuni"), "-o", os.path.join(out, "nuni")], out)
    build(["rustc", "-O", "--edition=2021", os.path.join(root, "rust", "main.rs"), "-o", os.path.join(out, "rust")], out)
    if go:
        build([go, "build", "-o", os.path.join(out, "go"), "."], os.path.join(root, "go"))
    names = ["nuni", "rust"] + ["go"] * bool(go)
    binary = {name: os.path.join(out, name) for name in names}
    source = os.path.join(out, "source")
    with open(source, "wb") as f:
        subprocess.run([binary["rust"], "--source"], stdout=f, check=True)
    times, code = {name: [] for name in names}, {}
    for _ in range(runs):
        for name in names:
            with open(source, "rb") as f:
                start = time.perf_counter()
                p = subprocess.run([binary[name], "--stdin"], stdin=f, stdout=subprocess.PIPE, check=True)
                times[name].append(time.perf_counter() - start)
            code[name] = p.stdout
    print(f"load {os.getloadavg()[0]:.1f}; {runs} runs: best and median milliseconds, peak MB")
    for name in names:
        if code[name] != code["rust"]:
            sys.exit(f"{name} compiled to something else than rust")
        with open(source, "rb") as f:
            p = subprocess.run([peak, binary[name], "--stdin"], stdin=f, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        best, median = min(times[name]) * 1000, statistics.median(times[name]) * 1000
        print(f"{name:6}{best:8.1f}{median:8.1f}{int(p.stderr) / 1024:8.0f}")


main()
