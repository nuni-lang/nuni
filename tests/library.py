#!/usr/bin/env python3
"""Builds the programs in `nuni/tests/run`, which use all of the library, and looks whether each prints what is in the file `.out` beside it.

    tests/library.py COMPILER [NAME...]

They are compiled with the checks of the compiler of C and of the runtime, which find an object that is used after it is freed, or never freed.
"""

import pathlib
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

import checked

CASES = pathlib.Path(__file__).resolve().parent.parent.parent / "nuni/tests/run"
# Where this compiler is right all the same.
ON_PURPOSE = {"eval_order": "in which order values of a module are computed that do not need each other is not specified"}

compiler = str(pathlib.Path(sys.argv[1]).resolve())


def case(file, directory):
    out = f"{directory}/{file.stem}"
    done = subprocess.run([compiler, "translate", str(file), out + ".c"], capture_output=True, text=True, timeout=60)
    if done.returncode:
        return "not built: " + (done.stdout + done.stderr)[:600]
    if wrong := checked.compile(out + ".c", out):
        return "C: " + wrong[:600]
    done = subprocess.run([out], capture_output=True, timeout=60)
    # How a program stops is told in two lines after what it printed.
    said = done.stdout + (done.stderr.split(b"\n")[0] + b"\nexit %d\n" % done.returncode if done.returncode else b"")
    if said != file.with_suffix(".out").read_bytes():
        return f"it prints other than it should, and ends with {done.returncode}: {done.stdout[-300:]!r} {done.stderr[:1500].decode(errors='replace')}"
    return None


if __name__ == "__main__":
    files = [file for file in sorted(CASES.glob("*.nuni")) if file.stem not in ON_PURPOSE and (not sys.argv[2:] or file.stem in sys.argv[2:])]
    with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor(4) as pool:
        results = list(zip(files, pool.map(lambda file: case(file, directory), files)))
    wrong = [(file.stem, said) for file, said in results if said]
    for name, said in wrong:
        print(f"-- {name}\n{said}")
    print(f"{len(results) - len(wrong)} of {len(results)} right")
    sys.exit(bool(wrong))
