"""The cases of the specification, in `nuni/tests/conformance`: what this compiler says of each, and what it should.

    python3 tests/conformance.py COMPILER [all | CHAPTER | CHAPTER/CASE]…

A case is a file or a small project, and says in its files what it expects: whether a module is accepted, or in which phase it is rejected, and where. What this compiler does not know yet
is counted apart, and so are the few cases where it differs on purpose. With names of chapters or cases, each that is wrong is told, and else only the numbers. It fails if fewer cases are right than `RIGHT` says, which is to be raised as the compiler learns.
"""
import re
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

COMPILER = str(Path(sys.argv[1]).resolve())
CASES = Path(__file__).resolve().parent.parent.parent / "nuni/tests/conformance"
RIGHT = {"grammar": 50, "imports": 12, "layout": 13, "lex": 50, "main": 12, "names": 100, "patterns": 28, "types": 138}

# Why this compiler is right all the same: `nuni/docs/compiler.md`, "What step 3 does differently".
END = "what is missing is told where the text before it ends, and not at the start of what comes next"
ON_PURPOSE = {
    "grammar/annotation-without-definition.nuni": END,
    "grammar/doc-comment-dangling.nuni": END,
    "grammar/header-only-imports.nuni": END,
    "grammar/expr-paren-negation-cr.nuni": "a carriage return alone counts as nothing",
    "grammar/expr-paren-operator-cr-close.nuni": "a carriage return alone counts as nothing",
    "grammar/expr-prefix-negation-cr.nuni": "a carriage return alone counts as nothing",
    "grammar/nesting-limit.nuni": "there is no limit",
    "grammar/header-exposes-dot-dot-operator.nuni": "the operator is underlined without its parentheses",
    "grammar/import-exposes-dot-dot-operator.nuni": "the operator is underlined without its parentheses",
    "grammar/deriving.nuni": "it is only about syntax, and derives classes of its own",
    "types/let-once-annotated.nuni": "the type that says too much is underlined, and not the name before it",
    "types/pattern-ctor-class.nuni": "the part of the pattern that is wrong is underlined, and not all of it",
    "types/import-ctor-pattern-mismatch": "the part of the pattern that is wrong is underlined, and not all of it",
    "types/pattern-list-mismatch.nuni": "the part of the pattern that is wrong is underlined, and not all of it",
    "types/import-alias-mismatch": "the field that is wrong is underlined, and not the whole record",
    "types/record-field-order.nuni": "the field that is wrong is underlined, and not the whole record",
    "names/top-level-cycle-through-lambda.nuni": "it is only about names, and its types have no end",
    "names/instance.nuni": "it is only about names, and has an instance for a type of another kind",
    "grammar/type-context-one-in-parens.nuni": "all that stands in the parentheses is underlined",
}

PHASES = {"syntax": 1, "imports": 2, "names": 3, "types": 4, "patterns": 5, "main": 6}
SAID = rb"(?:-- [\w-]+: .*\n)*"


def expected(file):
    """The verdict, the phase of a rejection, and the places. What says so is taken out of the file, as the places are counted without it."""
    text = file.read_bytes()
    head = re.match(SAID, text)[0]
    file.write_bytes(text[len(head):])
    head = head.decode()
    verdict = re.search(r"^-- expect: (\S+) ?(\S*)", head, re.M)
    places = re.findall(r"^-- expect-region: (\S+)$", head, re.M)
    return verdict and ({"project-error": "cycle"}.get(verdict[1], verdict[1]), PHASES.get(verdict[2]), places)


def judge(case, directory):
    path = Path(directory) / case.relative_to(CASES)
    path.parent.mkdir(parents=True, exist_ok=True)
    if str(case.relative_to(CASES)) in ON_PURPOSE:
        return "on purpose", ""
    if case.is_dir():
        shutil.copytree(case, path)
        if not (path / "nuni.toml").exists():
            (path / "nuni.toml").write_text('[project]\nname = "p"\n')
    else:
        path = path.with_suffix("")
        (path / "src").mkdir(parents=True)
        (path / "nuni.toml").write_text('[project]\nname = "p"\n')
        shutil.copy(case, path / "src/Main.nuni")
    says = {file: expected(file) for file in sorted(path.rglob("*.nuni"))}
    done = subprocess.run([COMPILER, "verdicts", str(path)], capture_output=True, text=True, timeout=60)
    if done.returncode or done.stderr:
        return "wrong", done.stderr or f"it ends with {done.returncode}"
    verdicts, problems = {}, []
    for line in done.stdout.splitlines():
        first, rest = line.split(" ", 1)
        if first.isdigit():
            problems.append((int(first), *rest.split(" ", 1)))
        else:
            verdicts[rest] = first
    if any(code == 0 for code, _, _ in problems):
        return "not yet", ""
    for file, wanted in says.items():
        if not wanted:
            continue
        verdict, phase, places = wanted
        own = [(code, at) for code, at, where in problems if where == str(file)]
        found = verdicts.get(str(file))
        if found != verdict or phase and min(code // 1000 for code, _ in own) != phase:
            return "wrong", f"{file.name} is {found} {own}, and not {verdict} {phase or ''}"
        for place in places:
            if place not in [at for _, at in own]:
                return "wrong", f"{file.name}: {own} is not at {place}"
    return "right", ""


asked = [name for name in sys.argv[2:] if name != "all"]
cases = [case for chapter in sorted(CASES.iterdir()) if chapter.is_dir() for case in sorted(chapter.iterdir()) if case.is_dir() or case.suffix == ".nuni"]
cases = [case for case in cases if not asked or any(str(case.relative_to(CASES)).startswith(name) for name in asked)]
with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor(4) as pool:
    results = list(zip(cases, pool.map(lambda case: judge(case, directory), cases)))
counts = {}
for case, (result, why) in results:
    counts.setdefault(case.parent.name, Counter())[result] += 1
    if result == "wrong" and sys.argv[2:]:
        print(f"{case.relative_to(CASES)}: {why}")
failed = False
for chapter, found in counts.items():
    fewer = not asked and found["right"] < RIGHT.get(chapter, 0)
    failed |= fewer
    print(f"{chapter:10}{found['right']:5} right{found['not yet']:5} not yet{found['on purpose']:4} on purpose{found['wrong']:5} wrong" + (f", and {RIGHT[chapter]} were right before" if fewer else ""))
sys.exit(failed)
