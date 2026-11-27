#!/usr/bin/env python3
"""M4 record workloads (plan I5): one module with a record alias of 5,000·k fields, a function
`f : R -> R` applied 1,000·k times in a chain, and 1,000·k field accesses. `closed` uses a
closed alias, `ext` an extensible one (`R a`). Each must end Accept, linear in k, with no
Limit. Usage: recgen.py OUT_DIR [ELM_JSON]"""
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


for k in (1, 2, 4):
    n, m = 5000 * k, 1000 * k
    fields = "\n".join(("    { " if i == 0 else "    , ") + f"f{i} : Int" for i in range(n)) + "\n    }\n"
    values = "\n".join(("    { " if i == 0 else "    , ") + f"f{i} = {i}" for i in range(n))
    chain = "".join(f"\n\nx{i} =\n    f x{i - 1}\n" for i in range(1, m))
    access = "".join(f"\n\na{i} =\n    x{i % m}.f{(i * 7) % n}\n" for i in range(m))
    head = "module Main exposing (..)\n\n\n"
    closed = (head + "type alias R =\n" + fields + "\n\nf : R -> R\nf r =\n    r\n\n\nx0 : R\nx0 =\n"
              + values + "\n    }\n" + chain + access)
    ext_fields = fields.replace("    { f0 : Int", "    { a | f0 : Int", 1)
    ext = (head + "type alias R a =\n" + ext_fields + "\n\nf : R a -> R a\nf r =\n    r\n\n\nx0 =\n"
           + values + "\n    , extra = ()\n    }\n" + chain + access)
    put(f"rec-closed-{k}x", closed)
    put(f"rec-ext-{k}x", ext)
