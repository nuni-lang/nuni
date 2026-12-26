#!/usr/bin/env python3
"""Compile 200 Sprig modules. Usage: bench/parallel/run.py NUNI [RUNS]"""
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import time

root = Path(__file__).resolve().parent
compiler = root.parent / "compiler"
out = root.parents[1] / "target" / "bench" / "parallel"
names = ("module", "phase", "rust", "go")


def module(index):
    # The header names the signatures this file imports from the shared table.
    keys = [(23 * index + 157 * j) % 4096 for j in range(24)]
    imports = " ".join(f"id{k} wrap{k}" for k in keys)
    lines = [f'{imports}\tfun prev0(n) = ["module{index}"];']
    # Permute the sizes so that the largest files don't all come last.
    for i in range(1, 2 + 73 * index % 200):
        k = keys[(i - 1) % len(keys)]
        lines.append(f'''fun pair{i}(x) = x :: wrap{k}(x);
fun prev{i}(n) =
  let copy = id{k} in
  let label = copy("row" ++ "{i}") in
  let base = copy({i % 97} + 2 * {i % 19}) in
  let values = base :: pair{i}(n) in
  if n < 1 then label :: prev{i-1}(0) else prev{i}(n - 1);''')
    return "\n".join(lines)


def build(nuni):
    out.mkdir(parents=True, exist_ok=True)
    go = os.environ.get("GO") or shutil.which("go") or "/home/brielov/Work/nuni/target/tools/go/bin/go"
    env = dict(os.environ, CARGO_TARGET_DIR=str(out / "cargo"), GOCACHE=str(out / "gocache"))

    def run(*args, cwd=out):
        subprocess.run(args, cwd=cwd, env=env, check=True)

    run("cc", "-O2", root.parent / "peak.c", "-o", "peak")
    # Stage the two entry points with the same passes as bench/compiler.
    src = out / "nuni" / "src"
    src.mkdir(parents=True, exist_ok=True)
    shutil.copy(compiler / "nuni/nuni.toml", src.parent)
    for path in (compiler / "nuni/src").glob("*.nuni"):
        if path.stem not in ("Main", "Compiler", "Workload"):
            shutil.copy(path, src)
    for path in (root / "nuni").glob("*.nuni"):
        shutil.copy(path, src)
    for mode in ("Module", "Phase"):
        run(nuni, "build", "--release", src / f"By{mode}.nuni", "-o", out / mode.lower())

    (out / "Cargo.toml").write_text(f'''[workspace]
[package]
name = "parallel"
version = "0.1.0"
edition = "2021"

[[bin]]
name = "rust"
path = "{root / 'rust/main.rs'}"

[dependencies]
rayon = "=1.12.0"

[profile.gate]
inherits = "release"
''')
    run("cargo", "build", "--offline", "-j", "4", "--profile", "gate")
    shutil.copy(out / "cargo/gate/rust", out / "rust")

    project = out / "sprig"
    project.mkdir(exist_ok=True)
    for path in ("go.mod", "emit.go", "infer.go", "syntax.go"):
        shutil.copy(compiler / "go" / path, project)
    shutil.copy(root / "go/main.go", project)
    run(go, "build", "-o", out / "go", ".", cwd=project)


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit("usage: bench/parallel/run.py NUNI [RUNS]")
    nuni = Path(sys.argv[1]).resolve()
    runs = int(sys.argv[2]) if len(sys.argv) > 2 else 3
    if runs < 1:
        sys.exit("RUNS must be positive")
    build(nuni)
    source = out / "source"
    source.write_text("\n\n".join(module(i) for i in range(200)))
    expected = None
    print(f"load {os.getloadavg()[0]:.1f}; {runs} runs: best and median milliseconds, peak MiB")
    print("cores  program      best   median     peak")
    for cores in (1, 2, 4, 8, 12, 24):
        n = str(cores)
        env = dict(os.environ, NUNI_CORES=n, RAYON_NUM_THREADS=n, GOMAXPROCS=n)
        times = {name: [] for name in names}
        for turn in range(runs + 1):
            for name in names:
                peak = turn == runs
                command = [out / "peak", out / name] if peak else [out / name]
                with source.open("rb") as f:
                    start = time.perf_counter()
                    p = subprocess.run(command, stdin=f, env=env, stdout=subprocess.PIPE,
                                       stderr=subprocess.PIPE if peak else None, check=True)
                    elapsed = (time.perf_counter() - start) * 1000
                if expected is None:
                    expected = p.stdout
                    if expected.count(b"fn prev0\n") != 200:
                        sys.exit("missing modules")
                if p.stdout != expected:
                    sys.exit(f"{name} on {cores} cores produced different bytecode")
                if peak:
                    best, median = min(times[name]), statistics.median(times[name])
                    print(f"{cores:5}  {name:8}{best:9.1f}{median:9.1f}{int(p.stderr)/1024:9.1f}", flush=True)
                else:
                    times[name].append(elapsed)


if __name__ == "__main__":
    main()
