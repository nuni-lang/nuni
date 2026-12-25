#!/usr/bin/env python3
"""Compares this front end with the Rust one: compare.py tokens|cst [--damage SEED] [--jobs N] [FILE...]

Without files it takes every .nuni file of the repository. With --damage each file is changed at a few places first, so
that most have errors. Both must print the same, problems included.
"""

import argparse, concurrent.futures, os, pathlib, random, re, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RUST = os.environ.get("NUNI", ROOT / "target/gate/nuni")
NUNI = HERE / ".nuni/Main"
LEXICAL = {f"[syntax {n}]" for n in (1002, 1004, 1005, 1006, 1011, 1012, 1013, 1014, 1019)}
PIECES = """( ) [ ] { } , \\ _ -> => = | : :: .. . - -- {- -} {-| \" \"\"\" ' ' + ++ |> let in if then else case of type alias
module exposing import as where class instance deriving port infix effect x X A.b A. 0x 0xF 01 1. 1.5 1e 1e5 \\n \\u{ é É 世""".split() + ["\n", "\n\n", "\n    ", " ", "  ", "\t", "\r", "\0", "\n  }"]


def damaged(data, rng):
    for _ in range(rng.randint(1, 4)):
        at = rng.randint(0, len(data))
        piece = rng.choice(PIECES).encode()
        kind = rng.randrange(5)
        if kind == 0:
            data = data[:at] + data[at + rng.randint(1, 12):]
        elif kind == 1:
            data = data[:at] + piece + data[at:]
        elif kind == 2:
            data = data[:at] + piece + data[at + len(piece):]
        elif kind == 3:
            end = at + rng.randint(1, 60)
            data = data[:at] + data[at:end] * 2 + data[end:]
        elif rng.random() < 0.2:
            data = data[:at] + bytes([rng.randrange(256)]) + data[at:]
        else:
            data = data[:at] + b" " * rng.randint(1, 8) + data[at:]
    return data


def output(command, what):
    done = subprocess.run(command, capture_output=True, timeout=60)
    problems = done.stderr.splitlines()
    if what == "tokens":
        problems = [p for p in problems if any(code.encode() in p for code in LEXICAL)]
    # How many � stand for broken bytes is not the same in the two libraries.
    return done.returncode, re.sub("�+".encode(), b"?", done.stdout), problems


def compare(what, path, seed, scratch):
    if seed is not None:
        data = damaged(pathlib.Path(path).read_bytes(), random.Random(f"{seed} {path}"))
        path = os.path.join(scratch, f"{abs(hash(path))}.nuni")
        pathlib.Path(path).write_bytes(data)
    rust = output([RUST, "dump", what, path], what)
    nuni = output([NUNI, what, path], what)
    if rust == nuni:
        if seed is not None:
            os.unlink(path)
        return path, bool(rust[2]), None
    for part, a, b in zip(("status", "output", "problems"), rust, nuni):
        if a != b:
            if part == "status":
                return path, True, f"status {a} and {b}"
            a, b = (x.splitlines() if part == "output" else x for x in (a, b))
            line = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            return path, True, f"{part} line {line + 1}: Rust {a[line:line + 1]}, nuni {b[line:line + 1]}"


def main():
    options = argparse.ArgumentParser()
    options.add_argument("what", choices=["tokens", "cst"])
    options.add_argument("--damage")
    options.add_argument("--jobs", type=int, default=4)
    options.add_argument("--show", type=int, default=10)
    options.add_argument("files", nargs="*")
    o = options.parse_args()
    files = o.files or subprocess.run(["git", "ls-files", "*.nuni"], cwd=ROOT, capture_output=True, text=True).stdout.split()
    files = [str(ROOT / f) for f in files]
    scratch = tempfile.mkdtemp()
    with concurrent.futures.ThreadPoolExecutor(o.jobs) as pool:
        results = list(pool.map(lambda f: compare(o.what, f, o.damage, scratch), files))
    wrong = [(path, difference) for path, _, difference in results if difference]
    for path, difference in wrong[: o.show]:
        print(f"{path}: {difference}")
    print(f"{len(results)} files, {sum(bad for _, bad, _ in results)} with problems, {len(wrong)} differ")
    sys.exit(bool(wrong))


main()
