#!/usr/bin/env python3
"""M4 record workloads (plan I5), each of which must end Accept, linear in k, with no Limit:
- `rec-{closed,ext}-Kx`: one module with a record alias of 5,000·k fields, a function
  `f : R -> R` applied 1,000·k times in a chain, and 1,000·k field accesses; `closed` uses a
  closed alias, `ext` an extensible one (`R a`);
- `rec-imported-{closed,ext}-Kx`: the same with the alias and `f` in another module (`Big`);
- `rec-imported-poly-Kx`: a polymorphic `big : { f0 : a, … } -> a` of 5,000·k fields in `Big`,
  used 1,000·k times (each use copies its non-ground record: the per-use budget);
- `mm-types-Kx`: 200·k modules, each using all 50 values of one module whose values have
  record types of 1,000 fields.
Usage: recgen.py OUT_DIR [ELM_JSON]"""
import os, sys

out = sys.argv[1]
elm_json = sys.argv[2] if len(sys.argv) > 2 else None


def put(name, src, extra=None):
    d = os.path.join(out, name)
    os.makedirs(os.path.join(d, "src"), exist_ok=True)
    with open(os.path.join(d, "src", "Main.elm"), "w") as f:
        f.write(src)
    for module, text in (extra or {}).items():
        with open(os.path.join(d, "src", module + ".elm"), "w") as f:
            f.write(text)
    if elm_json:
        with open(elm_json) as f, open(os.path.join(d, "elm.json"), "w") as g:
            g.write(f.read())


for k in (1, 2, 4, 8):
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

    # The same, imported: the alias and `f` in `Big`, the chain and accesses in `Main`.
    big_closed = ("module Big exposing (..)\n\n\ntype alias R =\n" + fields
                  + "\n\nf : R -> R\nf r =\n    r\n")
    big_ext = ("module Big exposing (..)\n\n\ntype alias R a =\n" + ext_fields
               + "\n\nf : R a -> R a\nf r =\n    r\n")
    ichain = chain.replace("    f x", "    Big.f x")
    main_closed = (head.replace("(..)\n\n\n", "(..)\n\nimport Big\n\n\n") + "x0 : Big.R\nx0 =\n"
                   + values + "\n    }\n" + ichain + access)
    main_ext = (head.replace("(..)\n\n\n", "(..)\n\nimport Big\n\n\n") + "x0 =\n"
                + values + "\n    , extra = ()\n    }\n" + ichain + access)
    put(f"rec-imported-closed-{k}x", main_closed, {"Big": big_closed})
    put(f"rec-imported-ext-{k}x", main_ext, {"Big": big_ext})

    # The product workloads stop at 4x: their cost is fields × uses by design (I5's
    # per-use budget bounds them), so they are not scaling workloads (plan M6).
    if k > 4:
        continue
    # mm-types: one module of 50 values with 1,000-field record types, 200·k users.
    lib_fields = "\n".join(("    { " if i == 0 else "    , ") + f"g{i} : Int" for i in range(1000)) + "\n    }\n"
    lib_value = "\n".join(("    { " if i == 0 else "    , ") + f"g{i} = {i}" for i in range(1000)) + "\n    }\n"
    lib = ("module Lib exposing (..)\n\n\ntype alias Big =\n" + lib_fields + "\n\nbase : Big\nbase =\n" + lib_value
           + "".join(f"\n\nv{j} : Big\nv{j} =\n    base\n" for j in range(50)))
    users = {}
    for u in range(200 * k):
        body = "".join(f"\n\nu{j} =\n    Lib.v{j}.g{(u + j) % 1000}\n" for j in range(50))
        users[f"User{u}"] = f"module User{u} exposing (..)\n\nimport Lib\n" + body
    imports = "".join(f"import User{u}\n" for u in range(200 * k))
    main = "module Main exposing (..)\n\n" + imports + "\n\nx =\n    User0.u0\n"
    users["Lib"] = lib
    put(f"mm-types-{k}x", main, users)

    # A polymorphic import used often: each use copies the record (non-ground).
    poly_fields = "\n".join(("    { " if i == 0 else "    , ") + f"f{i} : a" for i in range(n)) + "\n    }\n"
    big_poly = "module Big exposing (..)\n\n\nbig :\n" + poly_fields + "    -> a\nbig r =\n    r.f0\n"
    main_poly = "module Main exposing (..)\n\nimport Big\n" + "".join(f"\n\nu{i} =\n    Big.big\n" for i in range(m))
    put(f"rec-imported-poly-{k}x", main_poly, {"Big": big_poly})
