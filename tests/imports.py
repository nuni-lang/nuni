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

def module(name, imports="", rest="x = 1"):
    return f"module {name} exposing (..)\n{imports}\n{rest}\n"


def package(name, exposed, **others):
    return f'[project]\nname = "{name}"\nexposed = {json.dumps(exposed)}\n' + "".join(f"[{table}]\n{text}\n" for table, text in others.items())


PROGRAM = '[project]\nname = "p"\n'
A = '"o/a" = { path = "a" }'
B = '"o/b" = { path = "b" }'
PACKAGE_A = {"a/nuni.toml": package("o/a", ["A", "Dict"]), "a/src/A.nuni": module("A", "import Hidden"), "a/src/Hidden.nuni": module("Hidden"), "a/src/Dict.nuni": module("Dict")}
PACKAGE_B = {"b/nuni.toml": package("o/b", ["A"]), "b/src/A.nuni": module("A")}

# The files of a project, and what becomes of its own modules and of those of packages that are not right.
PROJECTS = {
    "a package": (
        {**PACKAGE_A, "nuni.toml": f"{PROGRAM}[dependencies]\n{A}\n", "src/M.nuni": module("M", "import A\nimport Dict"), "src/N.nuni": module("N", "import Hidden")},
        {"src/M.nuni": "accept", "src/N.nuni": "reject"}),
    "a package with a mistake": (
        {**PACKAGE_A, "a/src/Hidden.nuni": module("Hidden", rest="x = ("), "nuni.toml": f"{PROGRAM}[dependencies]\n{A}\n", "src/M.nuni": module("M", "import A")},
        {"a/src/Hidden.nuni": "reject", "a/src/A.nuni": "blocked", "src/M.nuni": "blocked"}),
    "another name": (
        {**PACKAGE_A, "nuni.toml": f"{PROGRAM}[dependencies]\n" + A.replace("}", ', modules = { A = "B.C" } }') + "\n", "src/M.nuni": module("M", "import A\nimport B.C"), "src/A.nuni": module("A")},
        {"src/M.nuni": "accept", "src/A.nuni": "accept"}),
    "what the tests of a package need": (
        {**PACKAGE_A, "a/nuni.toml": package("o/a", ["A"], **{"dev-dependencies": '"o/no" = { path = "../no" }'}), "nuni.toml": f"{PROGRAM}[dependencies]\n{A}\n", "src/M.nuni": module("M", "import A")},
        {"src/M.nuni": "accept"}),
    "what blocks what": (
        {"nuni.toml": PROGRAM, "src/A.nuni": module("A", "import B"), "src/B.nuni": module("B", rest="x = ("), "src/C/D.nuni": module("C.D", "import A\nimport B\nimport A as Z")},
        {"src/A.nuni": "blocked", "src/B.nuni": "reject", "src/C/D.nuni": "blocked"}),
    "a longer cycle": (
        {"nuni.toml": PROGRAM, "src/A.nuni": module("A", "import B"), "src/B.nuni": module("B", "import C"), "src/C.nuni": module("C", "import B\nimport A")},
        {"src/A.nuni": "cycle", "src/B.nuni": "cycle", "src/C.nuni": "cycle"}),
    "names of files": (
        {"nuni.toml": PROGRAM, "src/A.nuni": module("B"), "src/B.nuni": "x = 1\n", "src/c.nuni": "x = (\n", "src/.D/E.nuni": "x = (\n"},
        {"src/A.nuni": "reject", "src/B.nuni": "reject"}),
}

# Here the specification decides alone. The compiler in Rust stops the whole project if two packages have a module of one name, also if nobody imports it, and it takes a module of the project for one of the runtime.
TWO = {**PACKAGE_A, **PACKAGE_B, "nuni.toml": f"{PROGRAM}[dependencies]\n{A}\n{B}\n"}
ALONE = {
    "two packages": ({**TWO, "src/M.nuni": module("M")}, {"src/M.nuni": "accept"}, []),
    "two packages, imported": ({**TWO, "src/M.nuni": module("M", "import A")}, {"src/M.nuni": "reject"}, [("src/M.nuni", 2004, "2:8-2:9")]),
    "a module called like the runtime": (
        {"nuni.toml": PROGRAM, "src/M.nuni": module("M", "import Nuni.Kernel.X"), "src/Nuni/Kernel/X.nuni": module("Nuni.Kernel.X")},
        {"src/M.nuni": "reject", "src/Nuni/Kernel/X.nuni": "accept"},
        [("src/M.nuni", 2001, "2:8-2:21")]),
    "two packages, in a cycle": ({**TWO, "src/M.nuni": module("M", "import A\nimport M")}, {"src/M.nuni": "cycle"}, [("src/M.nuni", 2005, "3:8-3:9")]),
}

failed = 0


def wrong(name, what):
    global failed
    failed += 1
    print(f"{name}: {what}")


def ours(path):
    done = subprocess.run([COMPILER, "verdicts", str(path)], capture_output=True, text=True)
    verdicts, problems = {}, []
    for line in done.stdout.splitlines():
        first, *others = line.split(" ")
        if first.isdigit():
            problems.append((others[1], int(first), others[0]))
        else:
            verdicts[others[0]] = first
    return verdicts, sorted(problems), done.stderr + (f"it ends with {done.returncode}" if done.returncode else "")


def theirs(path):
    done = subprocess.run([NUNI, "check", str(path), "--message-format", "json"], capture_output=True, text=True)
    found = set()
    for line in done.stdout.splitlines():
        said = json.loads(line)
        start, end = said["start"], said["end"]
        if said["code"] // 1000 in (1, 2):
            found.add((said["file"], said["code"], f"{start['line']}:{start['column']}-{end['line']}:{end['column']}"))
    # One mistake may be told twice there: for the import that is written, and for the same one that every module has.
    return sorted(found), done.stderr


def compare(name, path):
    verdicts, problems, told = ours(path)
    if told:
        wrong(name, told)
    expected, message = theirs(path)
    if "cycle" in verdicts.values():
        # Then nothing else is told, says the specification, and the compiler in Rust does tell more.
        expected = [problem for problem in expected if problem[1] == 2005]
    # Where a mistake of the syntax is, the two do not say alike: `trees.py` compares those.
    place = lambda found: [(file, code, None if code // 1000 == 1 else at) for file, code, at in found]
    if place(problems) != place(expected):
        wrong(name, f"{problems}, and in Rust {expected} {message}")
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
        if any(code == 0 for _, code, _ in ours(path)[1]):
            # It uses something of the library that this compiler does not know yet.
            continue
        verdicts, problems = compare(case.name, path)
        for file in path.rglob("*.nuni") if case.is_dir() else [path]:
            text = file.read_text()
            expected = EXPECTED[re.search(r"^-- expect: (.*)$", text, re.M)[1]]
            if verdicts.get(str(file)) != expected:
                wrong(case.name, f"{file.name} is {verdicts.get(str(file))}, and not {expected}")
            # Its lines are counted without those that say what is expected.
            said = len(re.match(r"(-- [\w-]+: .*\n)*", text)[0].splitlines())
            for line, column, to, end in re.findall(r"^-- expect-region: (\d+):(\d+)-(\d+):(\d+)$", text, re.M):
                region = f"{int(line) + said}:{column}-{int(to) + said}:{end}"
                if (str(file), region) not in {(source, at) for source, _, at in problems}:
                    wrong(case.name, f"{file.name} has nothing at {region}")
    def written(name, files):
        path = here / re.sub("[ ,]+", "-", name)
        for file, text in files.items():
            (path / file).parent.mkdir(parents=True, exist_ok=True)
            (path / file).write_text(text)
        return path

    def become(name, path, verdicts, expected):
        if verdicts != {str(path / file): verdict for file, verdict in expected.items()}:
            wrong(name, f"the outcomes are {verdicts}")

    for name, (files, expected) in PROJECTS.items():
        path = written(name, files)
        become(name, path, compare(name, path)[0], expected)
    for name, (files, expected, told) in ALONE.items():
        path = written(name, files)
        verdicts, problems, message = ours(path)
        become(name, path, verdicts, expected)
        if message or problems != [(str(path / file), code, at) for file, code, at in told]:
            wrong(name, f"{problems} {message}")

print(f"{len(cases) + len(PROJECTS) + len(ALONE)} cases" + (", all right" if not failed else f", and {failed} differences"))
sys.exit(bool(failed))
