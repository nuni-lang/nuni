#!/usr/bin/env python3
"""Run the stream benchmarks with run.py NUNI [RUNS] [NAME ...].

A reference shared by multiple nuni programs is built and timed once. Set GO
to override the local Go installation. All generated files go under target/.
"""
import argparse
import os
from pathlib import Path
import statistics
import subprocess
import sys
import time

sys.dont_write_bytecode = True
from gen import data, generate

here = Path(__file__).resolve().parent
out = data.parent / "streams"
go = os.environ.get("GO", "/home/brielov/Work/nuni/target/tools/go/bin/go")


def references(name):
    if name.startswith("Lines"):
        return ["linesiter.rs", "lines.rs", "lines.go"]
    if name == "Fused" or name.startswith("Range"):
        return ["range.rs", "range.go"]
    return [name.lower() + ext for ext in (".rs", ".go")]


def build(source, nuni):
    binary = out / source.name
    if source.suffix == ".nuni":
        cmd = [nuni, "build", "--release", source, "-o", binary]
    elif source.suffix == ".go":
        cmd = [go, "build", "-o", binary, source]
    else:
        cmd = ["rustc", "--edition=2021", "-O", source, "-o", binary]
    subprocess.run(cmd, cwd=out, check=True)
    return binary


def measure(program, runs, copy):
    # Warm up the page cache. peak forks from a tiny executable, so the
    # child's high-water mark doesn't include the Python interpreter.
    dest = subprocess.DEVNULL if copy else subprocess.PIPE
    with data.open("rb") as f:
        warm = subprocess.run([out / "peak", program], stdin=f, stdout=dest,
                              stderr=subprocess.PIPE, check=True)
    peak = int(warm.stderr) / 1024
    if copy:
        with data.open("rb") as f:
            sample = f.read(3 * 65536 + 13)
        if subprocess.check_output([program], input=sample) != sample:
            sys.exit(f"{program} changed the bytes it copied")
    times = []
    for _ in range(runs):
        with data.open("rb") as f:
            start = time.perf_counter()
            p = subprocess.run([program], stdin=f, stdout=dest, check=True)
            times.append(time.perf_counter() - start)
        if p.stdout != warm.stdout:
            sys.exit(f"{program} produced inconsistent output")
    return statistics.median(times), min(times), peak, warm.stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("nuni", type=Path)
    parser.add_argument("runs", type=int, nargs="?", default=5)
    parser.add_argument("names", nargs="*")
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("runs must be positive")
    names = args.names or sorted(p.stem for p in here.glob("*.nuni"))
    if not names:
        parser.error("no nuni benchmarks found in bench/streams")
    out.mkdir(parents=True, exist_ok=True)
    os.environ.setdefault("GOCACHE", str(out / "go-cache"))
    os.environ.setdefault("GOPROXY", "off")
    os.environ["TMPDIR"] = str(out)
    if not data.exists() or data.stat().st_size != 210_000_000:
        generate()
    subprocess.run(["cc", "-O2", here.parent / "peak.c", "-o", out / "peak"], check=True)
    pairs = {name: [name + ".nuni", *references(name)] for name in names}
    programs = {}
    for group in pairs.values():
        for file in group:
            if file not in programs:
                programs[file] = build(here / file, args.nuni.resolve())
    print(f"{args.runs} runs, {data.stat().st_size:,} input bytes, Copy to /dev/null")
    print(f"{'program':14} {'implementation':17} {'median ms':>10} {'best ms':>10} {'peak MiB':>10}")
    results = {}
    for name, group in pairs.items():
        for file in group:
            if file not in results:
                results[file] = measure(programs[file], args.runs, name == "Copy")
            median, best, peak, result = results[file]
            if result != results[group[0]][3]:
                sys.exit(f"{name} gave {results[group[0]][3]!r}, {file} gave {result!r}")
            print(f"{name:14} {file:17} {median*1000:10.2f} {best*1000:10.2f} {peak:10.2f}", flush=True)


if __name__ == "__main__":
    main()
