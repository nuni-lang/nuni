#!/usr/bin/env python3
"""M4 guard row workloads (rows grown one field access at a time):
- `rowlist-N`: `f r = [ r.f0, …, r.f(N-1) ]`; `rowsum-N`: `f r = r.f0 + r.f1 + …`.
Each access adds a field to `r`'s row; a row must keep O(log N) segments and its repeat check
must stay off the long ones (perf-log, M4 guard). Judged on instruction counts: wall time hides
the superlinear term at these sizes. Past the work budget a `Limit` is allowed (I5).
Usage: rowgen.py OUT_DIR ELM_JSON"""
import os, sys

out, elm_json = sys.argv[1], sys.argv[2]
for n in (125, 250, 500, 1000, 2000, 4000):
    for kind in ("list", "sum"):
        d = os.path.join(out, f"row{kind}-{n}")
        os.makedirs(os.path.join(d, "src"), exist_ok=True)
        if kind == "list":
            body = "f r =\n    [ " + "\n    , ".join(f"r.f{i}" for i in range(n)) + "\n    ]\n"
        else:
            body = "f r =\n    r.f0\n" + "".join(f"        + r.f{i}\n" for i in range(1, n))
        with open(os.path.join(d, "src", "Main.elm"), "w") as f:
            f.write("module Main exposing (..)\n\n\n" + body)
        with open(elm_json) as f, open(os.path.join(d, "elm.json"), "w") as g:
            g.write(f.read())
