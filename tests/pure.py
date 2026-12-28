"""Only the edge of the compiler, `Main` and `Command`, touches anything outside of the program.

    python3 tests/pure.py

All other modules are functions from what they are given to what they give back. In nuni a type does not always say so, as `Env.arguments` or `Random.int 1 6` are ordinary values. So this
looks at what is imported: from the library only modules that compute, and nothing from the edge. A new module of the library has to be put into the list by somebody who has thought about it.
"""
import re
import sys
from pathlib import Path

COMPUTES = {
    "Bitwise", "Bytes", "Char", "Dict", "List", "Maybe", "Result", "Set", "String", "Tuple", "Toml", "Toml.Value",
}
# One stops the program, for what cannot be. The other says what `Debug.toString` does with a text, for the tests.
MAY_DEBUG = {"Impossible": {"Debug"}, "Term.Evaluate.Primitive": {"Debug"}}

SOURCES = Path(__file__).resolve().parent.parent / "src"


def is_edge(module):
    return module.split(".")[0] in ("Main", "Command")


def imports(text):
    """They stand together, before the first declaration. A line further down that looks like one is in a string or a comment."""
    start = re.search(r"^import ", text, re.M)
    if not start:
        return []
    rest = text[start.start():]
    end = re.search(r"^(?!import |--|\s|$)", rest, re.M)
    return re.findall(r"^import ([\w.]+)", rest[:end.start()] if end else rest, re.M)


modules = {".".join(path.relative_to(SOURCES).with_suffix("").parts): path.read_text() for path in SOURCES.rglob("*.nuni")}
wrong = []
for module, text in sorted(modules.items()):
    allowed = COMPUTES | {other for other in modules if not is_edge(other)} | MAY_DEBUG.get(module, set())
    # What the language itself imports needs no `import`. In a text or in a comment it is only spoken of.
    code = re.sub(r'(?s:\{-.*?-\})|"(?:\\.|[^"\\\n])*"|--.*', "", text)
    imported = set(imports(text)) | ({"Debug"} if re.search(r"\bDebug\.", code) else set())
    if not is_edge(module):
        wrong += [f"{module} imports {other}" for other in sorted(imported - allowed)]

print("\n".join(wrong) or f"{sum(not is_edge(module) for module in modules)} of {len(modules)} modules are pure, and the others are the edge")
sys.exit(bool(wrong))
