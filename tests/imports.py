"""Which module an import means, and what becomes of each module: against what the specification expects, and against the compiler in Rust.

    python3 tests/imports.py NUNI COMPILER

The cases are those of chapter 4 in `nuni/tests/conformance/imports`, and a few projects written here. A case says in each of its files what it expects.
"""
import json
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

NUNI, COMPILER = (str(Path(program).resolve()) for program in sys.argv[1:3])
CASES = Path(__file__).resolve().parent.parent.parent / "nuni/tests/conformance/imports"

EXPECTED = {"accept": "accept", "blocked": "blocked", "project-error": "cycle", "reject syntax": "reject", "reject imports": "reject"}

LIBRARY = {"dep/nuni.toml": '[project]\nname = "o/dep"\nexposed = ["A", "Dict"]\n', "dep/src/A.nuni": "module A exposing (..)\nimport Hidden\nx = 1\n", "dep/src/Hidden.nuni": "module Hidden exposing (..)\nx = 1\n", "dep/src/Dict.nuni": "module Dict exposing (..)\nx = 1\n"}
USES = '[project]\nname = "p"\n[dependencies]\n"o/dep" = { path = "dep" }\n'
PROJECTS = {
    "a package": {**LIBRARY, "nuni.toml": USES, "src/M.nuni": "module M exposing (..)\nimport A\nimport Dict\nimport Hidden\nx = 1\n"},
    "a package with a mistake": {**LIBRARY, "dep/src/Hidden.nuni": "module Hidden exposing (..)\nx = (\n", "nuni.toml": USES, "src/M.nuni": "module M exposing (..)\nimport A\nx = 1\n"},
    "another name": {**LIBRARY, "nuni.toml": USES.replace('"dep" }', '"dep", modules = { A = "B.C" } }'), "src/M.nuni": "module M exposing (..)\nimport A\nimport B.C\nx = 1\n", "src/A.nuni": "module A exposing (..)\nx = 1\n"},
    "what blocks what": {"nuni.toml": '[project]\nname = "p"\n', "src/A.nuni": "module A exposing (..)\nimport B\nx = 1\n", "src/B.nuni": "module B exposing (..)\nx = (\n", "src/C/D.nuni": "module C.D exposing (..)\nimport A\nimport B\nimport A as Z\nx = 1\n"},
    "names of files": {"nuni.toml": '[project]\nname = "p"\n', "src/A.nuni": "module B exposing (..)\nx = 1\n", "src/B.nuni": "x = 1\n", "src/c.nuni": "x = (\n", "src/.D/E.nuni": "x = (\n"},
}

failed = 0


def wrong(name, what):
    global failed
    failed += 1
    print(f"{name}: {what}")


def ours(path):
    done = subprocess.run([COMPILER, "modules", str(path)], capture_output=True, text=True)
    verdicts, problems = {}, set()
    for line in done.stdout.splitlines():
        first, *others = line.split(" ")
        if first.isdigit():
            problems.add((others[1], int(first), others[0]))
        else:
            verdicts[others[0]] = first
    return verdicts, problems, done.stderr


def theirs(path):
    done = subprocess.run([NUNI, "check", str(path), "--message-format", "json"], capture_output=True, text=True)
    found = set()
    for line in done.stdout.splitlines():
        said = json.loads(line)
        start, end = said["start"], said["end"]
        if said["code"] // 1000 in (1, 2):
            found.add((said["file"], said["code"], f"{start['line']}:{start['column']}-{end['line']}:{end['column']}"))
    return found, done.stderr


def compare(name, path):
    verdicts, problems, told = ours(path)
    if told:
        wrong(name, told)
    expected, message = theirs(path)
    if "cycle" in verdicts.values():
        # Then nothing else is told, says the specification, and the compiler in Rust does tell more.
        expected = {problem for problem in expected if problem[1] == 2005}
    # Where a mistake of the syntax is, the two do not say alike: `trees.py` compares those.
    place = lambda found: {(file, code, None if code // 1000 == 1 else at) for file, code, at in found}
    if place(problems) != place(expected):
        wrong(name, f"{sorted(problems)}, and in Rust {sorted(expected)} {message}")
    return verdicts, problems


with tempfile.TemporaryDirectory() as directory:
    here = Path(directory)
    cases = sorted(CASES.iterdir())
    for case in cases:
        path = here / case.name
        if case.is_dir():
            shutil.copytree(case, path)
            (path / "nuni.toml").write_text('[project]\nname = "p"\n')
        else:
            shutil.copy(case, path)
        verdicts, problems = compare(case.name, path)
        for file in path.rglob("*.nuni") if case.is_dir() else [path]:
            text = file.read_text()
            expected = EXPECTED[re.search(r"^-- expect: (.*)$", text, re.M)[1]]
            # The specification has a module that is never read as blocked, and here it is not there.
            if verdicts.get(str(file), "blocked") != expected:
                wrong(case.name, f"{file.name} is {verdicts.get(str(file))}, and not {expected}")
            # Its lines are counted without those that say what is expected.
            said = len(re.match(r"(-- [\w-]+: .*\n)*", text)[0].splitlines())
            for line, column, to, end in re.findall(r"^-- expect-region: (\d+):(\d+)-(\d+):(\d+)$", text, re.M):
                region = f"{int(line) + said}:{column}-{int(to) + said}:{end}"
                if (str(file), region) not in {(source, at) for source, _, at in problems}:
                    wrong(case.name, f"{file.name} has nothing at {region}")
    for name, files in PROJECTS.items():
        path = here / name.replace(" ", "-")
        for file, text in files.items():
            (path / file).parent.mkdir(parents=True, exist_ok=True)
            (path / file).write_text(text)
        compare(name, path)

print(f"{len(cases) + len(PROJECTS)} cases" + (", all right" if not failed else f", and {failed} differences"))
sys.exit(bool(failed))
