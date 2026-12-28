#!/usr/bin/env python3
"""Asks this compiler and the one in Rust the same, and tells where they differ.

    tests/compare.py NUNI COMPILER [NAME...]

tests/programs: files, and directories with a project. Both have to print what is in the file `.txt` beside the program, and end with the same exit code. The program that is made here runs once as it is, and once with
the checks of the compiler of C and of the runtime, which find an object that is used after it is freed, or never freed.

tests/mistakes: both have to find the same mistakes: the same number, and a place within what is underlined here. If they rightly
differ, the file says so in lines `-- instead: NUMBER LINE:COLUMN` with the reason.
"""

import json
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
RUNTIME = HERE.parent.parent / "nuni" / "runtime"
CHECKED = "-std=c11 -O1 -g -pthread -fno-strict-aliasing -fsanitize=address,undefined -fno-sanitize-recover=all -DNUNI_CHECK".split()

nuni, compiler = (str(pathlib.Path(path).resolve()) for path in sys.argv[1:3])


def run(*command):
    done = subprocess.run(command, capture_output=True, text=True, timeout=60)
    return done.returncode, done.stdout, done.stderr


def outside(file, directory):
    """A copy where no project is, as the other compiler only takes files of a project from its src. A directory is a project itself."""
    if file.is_dir():
        return pathlib.Path(shutil.copytree(file, f"{directory}/{file.name}.project"))
    return pathlib.Path(shutil.copy(file, directory))


def ended(result):
    """The stack that the runtime tells of a stop depends on what was put in place where, so only its first line counts."""
    code, out, err = result
    return code, out, err.split("\n")[0]


def program(file, directory):
    out = f"{directory}/{file.stem}"
    expected = file.with_suffix(".txt").read_text()
    file = outside(file, directory)
    code, said, err = run(compiler, "build", str(file), out)
    if code != 0:
        return "not built: " + said + err
    wanted = run(nuni, "build", str(file), "-o", out + ".other")
    if wanted[0] != 0:
        return "the other did not build it: " + wanted[2]
    wanted = ended(run(out + ".other"))
    if wanted[1] != expected:
        return f"the other prints {wanted[1]!r}"
    code, said, err = run("cc", *CHECKED, "-I", str(RUNTIME), out + ".c", "-o", out + ".checked", "-lm")
    if code != 0:
        return "not built with checks: " + err
    for binary in (out, out + ".checked"):
        found = ended(run(binary))
        if found != wanted:
            return f"{found} is not {wanted}"
    return None


def place(text):
    line, column = text.split(":")
    return int(line), int(column)


def mistakes(file, directory):
    text = file.read_text()
    file = outside(file, directory)
    lines = [line.split(" ") for line in run(compiler, "verdicts", str(file))[1].splitlines()]
    found = [line[:2] for line in lines if line[0].isdigit()]
    problems = [json.loads(line) for line in run(nuni, "check", "--message-format", "json", str(file))[1].splitlines()]
    wanted = [(str(p["code"]), f"{p['start']['line']}:{p['start']['column']}") for p in problems if p["kind"] == "error"]
    # What the other tells of patterns although a type is wrong is told here once the types are right.
    if any(not code.startswith("5") for code, _ in wanted):
        wanted = [(code, at) for code, at in wanted if not code.startswith("5")]
    # Where they differ and this one is right, the file says so, and why.
    if instead := re.findall(r"^-- instead: (\d+) (\S+)", text, re.M):
        wanted = instead
    same = len(found) == len(wanted) and all(
        code == other and place(span.split("-")[0]) <= place(at) <= place(span.split("-")[1]) for (code, span), (other, at) in zip(sorted(found), sorted(wanted)))
    return None if same else f"{found} is not {wanted}"


def main():
    names = sys.argv[3:]
    work = [(kind, file) for kind, where in ((program, "programs"), (mistakes, "mistakes")) for file in sorted(path for path in (HERE / where).iterdir() if path.suffix == ".nuni" or path.is_dir())
            if not names or file.stem in names]
    with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor(4) as pool:
        results = list(pool.map(lambda item: (item[1], item[0](item[1], directory)), work))
    wrong = [(file, why) for file, why in results if why]
    for file, why in wrong:
        print(f"{file.relative_to(HERE)}: {why}")
    print(f"{len(results) - len(wrong)} of {len(results)} the same")
    return 1 if wrong else 0


sys.exit(main())
