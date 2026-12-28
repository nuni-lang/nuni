"""Lays out programs made at random, with texts and comments of several lines at any place.

    python3 tests/random_layouts.py COMPILER [SEED [COUNT]]

Where such a text ends does not change with its indentation, so what follows it can end up too far to the left. The
command refuses to change what a program says, and laying a file out again must change nothing: both are looked at.
"""
import random
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

COMPILER = sys.argv[1]
SEED, COUNT = (int(given) for given in (sys.argv[2:] + ["1", "4000"][len(sys.argv) - 2:]))


def text():
    return '"""a\n' + " " * random.randrange(16) + '"""'


def space():
    comment = "{- c" + random.choice(["", "\n" + " " * random.randrange(16)]) + "-}"
    line = "\n" + " " * random.randrange(4, 24)
    return random.choices([" ", f" {comment} ", f" {comment}{line}", line], [88, 5, 2, 5])[0]


def term(depth):
    def inner():
        return expression(depth - 1)

    def items():
        return ("," + space()).join(inner() for _ in range(random.randint(0, 3)))

    if depth <= 0 or random.random() < 0.5:
        return random.choice([text(), text(), "a", "b", "1", "r.x", ".y", '"s"', "()"])
    return random.choice([
        lambda: f"({inner()})",
        lambda: f"[{items()}]",
        lambda: f"({inner()}, {inner()})",
        lambda: f"{{ x = {inner()}, y = {inner()} }}",
    ])()


def expression(depth):
    def part():
        return term(depth - 1)

    def inner():
        return expression(depth - 1)

    if depth <= 0 or random.random() < 0.2:
        return term(depth)
    return random.choice([
        lambda: space().join(part() for _ in range(random.randint(2, 4))),
        lambda: space().join(part() for _ in range(random.randint(2, 4))),
        lambda: f"{part()}{space()}{random.choice(['|>', '<|', '++', '+', '&&'])} {part()}",
        lambda: f"let p = {inner()}{space()}in {inner()}",
        lambda: f"case {inner()} of _ -> {inner()}",
        lambda: f"if {part()}{space()}then {part()} else {inner()}",
        lambda: f"\\q -> {inner()}",
    ])()


def program():
    depth = random.randint(1, 4)
    if random.random() < 0.5:
        return f"f = {expression(depth)}\n"
    indent = " " * random.choice([1, 2, 4, 6])
    lines = [random.choice(["", "", "x <- ", "let v = "]) + expression(depth) for _ in range(random.randint(0, 3))]
    return "f = do\n" + "".join(indent + line + "\n" for line in lines + [expression(depth)])


def layout(source):
    done = subprocess.run([COMPILER, "format", "-"], input=source, capture_output=True, text=True)
    return done.returncode, done.stdout, done.stderr


def check(source):
    code, once, message = layout(source)
    if code == 1 and "The formatter is wrong" not in message:
        return "no program"
    if code != 0:
        return f"{source}ended with {code}: {message}"
    return "right" if layout(once)[1] == once else f"{source}is another one the second time"


random.seed(SEED)
with ThreadPoolExecutor(4) as pool:
    results = list(pool.map(check, [program() for _ in range(COUNT)]))
wrong = [result for result in results if result not in ("right", "no program")]
print("\n\n".join(wrong[:5]))
print(f"{results.count('right')} right, {results.count('no program')} have a mistake in their syntax, {len(wrong)} wrong")
sys.exit(bool(wrong))
