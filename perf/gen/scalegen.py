#!/usr/bin/env python3
"""M6 adversarial workloads the architecture lists that no generator made (plan M6,
Invariants: adversarial). Usage: scalegen.py OUT_DIR ELM_JSON
- `chain10k-Kx`: 1,250·K modules, each importing the one before (10,000 at 8x): a serial
  dependency chain as deep as the project.
- `importers-Kx`: 125·K modules each importing `Big`, a module of 1,250·K values (1,000
  importers of 10,000 values at 8x): both grow.
- `importers-iface-Kx`: 1,000 importers of a `Big` of 1,250·K values: only the interface
  grows, so the cost per importer must not (architecture: Performance workloads).
- `listchain-Kx`: 12,500·K definitions, each wrapping the previous one in `List` (100,000 at
  8x): the type nests as deep as the chain, so inference ends in a `limit` (I5) in time
  linear in the chain.
- `big-alone-Kx`: `Big` of 1,250·K values alone, for the per-importer cost
  (Ir(importers-iface) − Ir(big-alone)) / 1,000."""
import os, shutil, sys

out, elm_json = sys.argv[1], open(sys.argv[2]).read()


def put(name, modules):
    d = os.path.join(out, name)
    if os.path.exists(d):
        shutil.rmtree(d)
    os.makedirs(os.path.join(d, "src"))
    open(os.path.join(d, "elm.json"), "w").write(elm_json)
    for fname, text in modules:
        open(os.path.join(d, "src", fname), "w").write(text)


def big(values):
    body = "".join(f"v{j} : Int\nv{j} =\n    {j}\n\n\n" for j in range(values))
    return ("Big.elm", "module Big exposing (..)\n\n\n" + body)


def importer(i, values):
    a, b = i % values, (i * 7 + 3) % values
    return (f"U{i}.elm", f"module U{i} exposing (u)\n\nimport Big\n\n\nu : Int\nu =\n    Big.v{a} + Big.v{b}\n")


for k in (1, 2, 4, 8):
    n = 1250 * k
    chain = [("M0.elm", "module M0 exposing (f)\n\n\nf : Int\nf =\n    1\n")]
    chain += [(f"M{i}.elm", f"module M{i} exposing (f)\n\nimport M{i - 1}\n\n\nf : Int\nf =\n    M{i - 1}.f + 1\n") for i in range(1, n)]
    chain.append(("Main.elm", f"module Main exposing (x)\n\nimport M{n - 1}\n\n\nx : Int\nx =\n    M{n - 1}.f\n"))
    put(f"chain10k-{k}x", chain)
    values = 1250 * k
    put(f"importers-{k}x", [big(values)] + [importer(i, values) for i in range(125 * k)])
    put(f"importers-iface-{k}x", [big(values)] + [importer(i, values) for i in range(1000)])
    put(f"big-alone-{k}x", [big(values)])
    chain = "".join(f"\n\nx{i} =\n    [ x{i - 1} ]\n" for i in range(1, 12500 * k))
    put(f"listchain-{k}x", [("Main.elm", "module Main exposing (..)\n\n\nx0 =\n    1\n" + chain)])
