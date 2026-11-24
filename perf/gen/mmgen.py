import os, sys, shutil
W = sys.argv[1]; ELM = open(sys.argv[2]).read()
def module(i, imports, ndefs=20):
    out = [f"module M{i} exposing (..)\n\n"]
    for j, how in imports:
        out.append(f"import M{j} exposing (..)\n" if how == "open" else f"import M{j} as A{j}\n")
    out.append("\n\n")
    for d in range(ndefs):
        out.append(f"{{-| Definition {d}. -}}\nm{i}f{d} : a -> b -> a\nm{i}f{d} x _ =\n    -- keep the first argument\n    x\n\n\n")
        out.append(f"m{i}g{d} =\n    \\a b -> m{i}f{d} a b\n\n\n")
    for k, (j, how) in enumerate(imports):
        use = f"m{j}f{k % ndefs}" if how == "open" else f"A{j}.m{j}g{k % ndefs}"
        out.append(f"m{i}u{k} =\n    {use} {k} \"s\"\n\n\n")
    out.append(f"m{i}r n =\n    case n of\n        0 ->\n            {{ a = n, b = \"x\" }}\n\n        _ ->\n            {{ a = n + 1, b = \"y\" }}\n")
    return "".join(out)
def put(name, mods):
    d = os.path.join(W, name)
    if os.path.exists(d): shutil.rmtree(d)
    os.makedirs(os.path.join(d, "src"))
    open(os.path.join(d, "elm.json"), "w").write(ELM)
    for fname, text in mods:
        open(os.path.join(d, "src", fname), "w").write(text)
for k in (1, 2, 4, 8):
    # wide: 250k modules, each importing up to 6 earlier ones (mixed open and qualified)
    n = 250 * k; mods = []
    for i in range(n):
        cands = sorted({j for j in (i - 1, i // 2, i // 3, i - 7, i - 31, (i * 7) % max(i, 1)) if 0 <= j < i})
        mods.append((f"M{i}.elm", module(i, [(j, "open" if t % 2 == 0 else "qual") for t, j in enumerate(cands)])))
    mods.append(("Main.elm", "module Main exposing (main)\n\n" + "".join(f"import M{i}\n" for i in range(n - 10, n)) + "\n\nmain =\n    1\n"))
    put(f"mm-wide-{k}x", mods)
    # chain: 100k modules, each importing the previous one (serial dependency depth n)
    n = 100 * k; mods = []
    for i in range(n):
        mods.append((f"M{i}.elm", module(i, [(i - 1, "open")] if i else [])))
    mods.append(("Main.elm", f"module Main exposing (main)\n\nimport M{n-1}\n\n\nmain =\n    1\n"))
    put(f"mm-chain-{k}x", mods)
for k in (1, 2, 4, 8):
    # layered: 250k modules in 10 layers; each imports up to 6 modules of earlier layers
    n = 250 * k; w = n // 10; mods = []
    for i in range(n):
        layer = i // w
        if layer == 0:
            imps = []
        else:
            lo = (layer - 1) * w
            cands = sorted({lo + (i * p) % w for p in (1, 3, 7)} | {(i * 13) % (layer * w), (i * 17) % (layer * w)})
            imps = [(j, "open" if t % 2 == 0 else "qual") for t, j in enumerate(cands)]
        mods.append((f"M{i}.elm", module(i, imps)))
    mods.append(("Main.elm", "module Main exposing (main)\n\n" + "".join(f"import M{i}\n" for i in range(n - w, n)) + "\n\nmain =\n    1\n"))
    put(f"mm-layer-{k}x", mods)
