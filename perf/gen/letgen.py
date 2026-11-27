#!/usr/bin/env python3
"""M4 let-polymorphism workloads (plan I5):
- `let-dag-L`, `top-dag-L`: `x_k = ( x_(k-1), x_(k-1) )` for k up to L, `x_0 = "s"`, in a
  `let` and at top level: the type is a DAG of L levels (shared nodes) whose tree has 2^L
  leaves. Must end Accept, with no Limit, at L = 20; 10 and 15 for scaling.
- `poly-dag-L`: the same from `x_0 = \\a -> a`, generalized at every level, so each instance
  has its own variables: 2^L distinct ones at level L, exponential in any HM checker (the
  architecture's exponential let-polymorphism): it stays within I5 (a Limit, reached in time
  proportional to the budget).
- `let-double-L`: the doubling form `f_k x = f_(k-1) (f_(k-1) x)`, `f_0 x = ( x, x )`, whose
  type nests 2^L deep: a Limit (type depth) is allowed; linear up to it.
Usage: letgen.py OUT_DIR [ELM_JSON]"""
import os, sys

out = sys.argv[1]
elm_json = sys.argv[2] if len(sys.argv) > 2 else None


def put(name, src):
    d = os.path.join(out, name)
    os.makedirs(os.path.join(d, "src"), exist_ok=True)
    with open(os.path.join(d, "src", "Main.elm"), "w") as f:
        f.write(src)
    if elm_json:
        with open(elm_json) as f, open(os.path.join(d, "elm.json"), "w") as g:
            g.write(f.read())


for levels in (10, 15, 20):
    tuples = [f"x{k} =\n    ( x{k - 1}, x{k - 1} )\n" for k in range(1, levels + 1)]
    put(f"top-dag-{levels}", "module Main exposing (..)\n\n\n" + "\n\n".join(['x0 =\n    "s"\n'] + tuples))
    put(f"poly-dag-{levels}", "module Main exposing (..)\n\n\n" + "\n\n".join(["x0 =\n    \\a -> a\n"] + tuples))
    body = "".join(
        f"        x{k} =\n            ( x{k - 1}, x{k - 1} )\n\n" for k in range(1, levels + 1)
    )
    put(
        f"let-dag-{levels}",
        "module Main exposing (..)\n\n\nmain_ =\n    let\n        x0 =\n            \"s\"\n\n"
        + body
        + f"    in\n    x{levels}\n",
    )
    defs = ["f0 x =\n    ( x, x )\n"] + [
        f"f{k} x =\n    f{k - 1} (f{k - 1} x)\n" for k in range(1, levels + 1)
    ]
    put(f"let-double-{levels}", "module Main exposing (..)\n\n\n" + "\n\n".join(defs))
