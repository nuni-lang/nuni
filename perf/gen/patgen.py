#!/usr/bin/env python3
"""M5 pattern workloads (plan M5, Performance workloads): checking patterns is linear or
n log n in the branches, and stays within I5.
- `case-ctor-N`, `case-int-N`, `case-str-N`: one `case` of N branches, all distinct (a union
  of N constructors; `Int` and `String` literals and a final `_`). Must end Accept.
- `case-int-rep-N`: the same over N/2 values, each twice: the first repeat is redundant, a
  Patterns rejection after exploring every branch.
- `small-after-big-N`: one `case` of N `Int` branches, then N small `case`s: the scratch is
  reset in time proportional to what each uses.
- `union-tuple-N`: a `case` over a pair of a union of N constructors and a `Bool`, every
  constructor with `True`, then `( _, False )`: Accept.
- `cons-chain-N`, `list-pattern-N`: one pattern `_ :: … :: _` and one `[ _, … ]` of N
  elements: no overflow, within I5.
- `missing-then-wild-N`: a `case` over a pair of unions of N + 1 and N constructors, N rows
  naming N of the first's constructors, then N rows of anything there (M5 guard B1: each such
  row had been copied into every constructor's matrix): Accept, linear.
Sizes 5,000, 10,000 and 20,000 (100,000 for the chains) for scaling.
Usage: patgen.py OUT_DIR [ELM_JSON]"""
import os, sys

out = sys.argv[1]
elm_json = sys.argv[2] if len(sys.argv) > 2 else None
HEAD = "module Main exposing (..)\n\n\n"


def put(name, src):
    d = os.path.join(out, name)
    os.makedirs(os.path.join(d, "src"), exist_ok=True)
    with open(os.path.join(d, "src", "Main.elm"), "w") as f:
        f.write(src)
    if elm_json:
        with open(elm_json) as f, open(os.path.join(d, "elm.json"), "w") as g:
            g.write(f.read())


def case(scrutinee, branches, indent=4):
    pad = " " * indent
    arms = "\n\n".join(f"{pad}    {p} ->\n{pad}        {e}" for p, e in branches)
    return f"{pad}case {scrutinee} of\n{arms}\n"


def union(n):
    return "type U\n    = " + "\n    | ".join(f"C{k}" for k in range(n)) + "\n\n\n"


for n in (5000, 10000, 20000):
    put(f"case-ctor-{n}", HEAD + union(n) + "f u =\n" + case("u", [(f"C{k}", str(k)) for k in range(n)]))
    ints = [(str(k), str(k)) for k in range(n)] + [("_", "0")]
    put(f"case-int-{n}", HEAD + "f n =\n" + case("n", ints))
    strs = [(f'"s{k}"', str(k)) for k in range(n)] + [("_", "0")]
    put(f"case-str-{n}", HEAD + "f s =\n" + case("s", strs))
    reps = [(str(k % (n // 2)), str(k)) for k in range(n)] + [("_", "0")]
    put(f"case-int-rep-{n}", HEAD + "f n =\n" + case("n", reps))
    small = "\n\n".join(
        f"g{k} m =\n" + case("m", [("Just 1", "1"), ("Just _", "2"), ("Nothing", "3")]) for k in range(n)
    )
    put(f"small-after-big-{n}", HEAD + "f n =\n" + case("n", ints) + "\n\n" + small)
    pairs = [(f"( C{k}, True )", str(k)) for k in range(n)] + [("( _, False )", "0")]
    put(f"union-tuple-{n}", HEAD + union(n) + "f u b =\n" + case("( u, b )", pairs))


for n in (1000, 2000, 10000):
    rows = [(f"( C{k}, D0 )", "()") for k in range(n)] + [(f"( _, D{k} )", "()") for k in range(n)]
    put(
        f"missing-then-wild-{n}",
        HEAD + union(n + 1) + union(n).replace("type U", "type V").replace("C", "D") + "f u v =\n" + case("( u, v )", rows),
    )


def lines(n, sep, open_="", close=""):
    """`n` anythings joined by `sep`, 100 per line (a line of 65,536 columns or more breaks
    layout: Elm's column is 16-bit)."""
    rows = [sep.join(["_"] * min(100, n - i)) for i in range(0, n, 100)]
    return open_ + (sep.rstrip() + "\n            ").join(rows) + close


for n in (25000, 50000, 100000):
    chain = lines(n, " :: ")
    put(f"cons-chain-{n}", HEAD + "f l =\n" + case("l", [(chain, "1"), ("_", "0")]))
    items = lines(n, ", ", "[ ", " ]")
    put(f"list-pattern-{n}", HEAD + "f l =\n" + case("l", [(items, "1"), ("_", "0")]))
