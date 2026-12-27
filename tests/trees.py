"""Compares the tree of a file with that of the Rust compiler.

    python3 tests/trees.py NUNI COMPILER FILE…

Both print an outline: `nuni dump cst` counts tokens, and `compiler syntax` counts characters. What is compared is the
kind and the span of every node, in the order they are written. If one of them finds a mistake, the first one of both has
to be in the same line instead, or this one right before the other: where something is missing, the Rust compiler tells of
the next word, and this one of the place after the last.
"""
import re
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

# What the Rust compiler calls the kinds of `Syntax`. What is missing here has no node of its own in the other tree.
KINDS = {
    "ModuleHeader": "Header", "ModuleName": "ModuleName", "Import": "Import", "ImportAlias": None,
    "Exposing": None, "ExposeAll": None, "ExposedName": "Exposed", "ExposedOperator": "Exposed",
    "InfixDecl": "Infix", "ValueDecl": "Definition", "TypeAlias": "TypeAlias", "CustomType": "Union", "Variant": "Constructor",
    "Deriving": "Deriving", "ClassDecl": "Class", "InstanceDecl": "Instance",
    "Annotation": "Annotation", "Context": None, "Constraint": "Constraint",
    "TVar": "TypeVariable", "TApp": "TypeVariable", "TCon": "Named", "TArrow": "Arrows", "TUnit": "UnitType", "TParen": "ParenthesesType",
    "TTuple": "TupleType", "TRecord": "RecordType", "TField": "TypeField",
    "PAnything": "Anything", "PVar": "Bind", "PAs": "As", "PCtor": "Construct", "PLiteral": "LiteralPattern", "PUnit": "UnitPattern",
    "PParen": "ParenthesesPattern", "PTuple": "TuplePattern", "PList": "ListPattern", "PCons": "Conses", "PRecord": "RecordPattern",
    "ELiteral": "Literal", "EVar": "Variable", "EOperatorRef": "OperatorName", "EAccessor": "Accessor", "EAccess": "Access", "ECall": "Call",
    "ENegate": "Negate", "EBinOps": "Operators", "Operator": "Operator", "EIf": "If", "ECase": "Case", "CaseBranch": None, "ELet": "Let",
    "LetDestructure": "Taken", "EDo": "Do", "DoBind": "BindStep", "DoLet": "LetStep", "ELambda": "Lambda", "EUnit": "Unit", "EParen": "Parentheses",
    "ETuple": "Tuple", "EList": "List", "ERecord": "Record", "ERecordUpdate": "Update", "EField": "Field", "File": None, "Eof": None,
}
MINE = {"ExposedValue": "Exposed", "ExposedOperator": "Exposed", "ExposedType": "Exposed", "ExposedUnion": "Exposed",
        "Equation": None, "Method": None, "Documentation": None, "Everything": None, "Only": None, "Alias": None}
TRIVIA = {"Whitespace", "Newline", "LineComment", "BlockComment", "DocComment", "Eof"}


# Files that are treated differently on purpose. A carriage return by itself counts as nothing, everywhere, and `infix` outside
# of the library is a mistake for `Meaning.Resolve`, so that the library can be read as well. The dump of the Rust compiler has
# two words for `::--`, which it reads as one.
ON_PURPOSE = {
    "expr-paren-negation-cr.nuni", "expr-prefix-negation-cr.nuni", "expr-operator-with-comment-chars.nuni",
    "infix-outside-kernel.nuni", "Infix.nuni", "Ops.nuni",
}


def output(*command):
    done = subprocess.run(command, capture_output=True)
    return done.returncode, done.stdout.decode("utf-8", "replace"), done.stderr.decode("utf-8", "replace")


def theirs(nuni, file):
    code, tokens, _ = output(nuni, "dump", "tokens", file)
    spans = [(kind, int(a), int(b)) for kind, a, b in re.findall(r"^(\w+) +(\d+)\.\.(\d+)", tokens, re.M)]
    with open(file, "rb") as opened:
        source = opened.read()
    # How many characters are before each byte.
    before = [0]
    for byte in source:
        before.append(before[-1] + (byte & 0xC0 != 0x80))
    nodes = []
    _, tree, _ = output(nuni, "dump", "cst", file)
    for kind, a, b in re.findall(r"^ *(\w+) (\d+)\.\.(\d+)", tree, re.M):
        if kind not in KINDS:
            return None
        inside = [span for span in spans[int(a):int(b)] if span[0] not in TRIVIA]
        if KINDS[kind] and inside:
            if kind == "ExposedName":
                inside = inside[:1]
            if kind == "ExposedOperator":
                inside = inside[1:-1]
            nodes.append((KINDS[kind], before[inside[0][1]], before[inside[-1][2]]))
    return nodes


def their_mistake(nuni, file):
    # The file by itself, as the others of its package may have mistakes of their own.
    with tempfile.TemporaryDirectory() as directory:
        alone = Path(directory) / Path(file).name
        shutil.copyfile(file, alone)
        _, out, err = output(nuni, "check", "--message-format", "short", alone)
    found = re.findall(r":(\d+):(\d+): error \[\w+ (1\d\d\d)\]", out + err)
    places = sorted((int(line), int(column)) for line, column, _ in found)
    return places[0] if places else None


def our_mistake(tree):
    found = re.search(r"^(\d+) (\d+):(\d+)", tree, re.M)
    return found and (int(found[2]), int(found[3]))


def is_same_place(file, first, second):
    if first is None or second is None:
        return first == second
    lines = Path(file).read_bytes().decode("utf-8", "replace").split("\n")
    between = [lines[second[0] - 1][second[1] - 1:]] + lines[second[0]:first[0] - 1] + [lines[first[0] - 1][:first[1] - 1]]
    without = re.sub(r"\{-(?!\|).*?-\}", "", re.sub(r"--.*", "", "\n".join(between)), flags=re.S)
    return first[0] == second[0] or first > second and not without.strip()


def ours(tree):
    nodes, above = [], []
    for indent, kind, a, b in re.findall(r"^( *)(\w+) (\d+) (\d+)", tree, re.M):
        del above[len(indent) // 2:]
        if above:
            above[-1][1] += 1
        # The other tree has one node for a row of `else if`.
        is_else_if = kind == "If" and above and above[-1] == ["If", 3]
        above.append([kind, 0])
        name = MINE.get(kind, kind)
        if name and not is_else_if:
            nodes.append((name, int(a), int(b)))
    return nodes


def compare(file):
    nuni, compiler = sys.argv[1:3]
    code, tree, problem = output(compiler, "syntax", file)
    theirs_ = theirs(nuni, file)
    if code not in (0, 1):
        return f"{file}: ended with {code}"
    if code == 1 or theirs_ is None:
        expected, found = their_mistake(nuni, file), our_mistake(tree + problem)
        return "mistake" if is_same_place(file, expected, found) else f"{file}: {expected} is {found} here"
    for a, b in zip(theirs_ + [None], ours(tree) + [None]):
        if a != b:
            return f"{file}: {a} is {b} here"
    return "same"


with ThreadPoolExecutor(4) as pool:
    results = list(pool.map(compare, [file for file in sys.argv[3:] if Path(file).name not in ON_PURPOSE]))
wrong = [result for result in results if result not in ("same", "mistake")]
print("\n".join(wrong[:60]))
print(f"{results.count('same')} trees the same, {results.count('mistake')} files with the same first mistake, {len(wrong)} differ")
sys.exit(bool(wrong))
