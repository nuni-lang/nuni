# W1–W3 workloads (milestone 1): python3 wgen.py <workloads dir>
# Reconstructed at milestone 3 close from the generated files; byte-identical to them.
import os, sys

W = sys.argv[1]
ELM = """{
    "type": "application",
    "source-directories": [
        "src"
    ],
    "elm-version": "0.19.1",
    "dependencies": {
        "direct": {
            "elm/core": "1.0.5",
            "elm/json": "1.1.3"
        },
        "indirect": {}
    },
    "test-dependencies": {
        "direct": {},
        "indirect": {}
    }
}
"""
H = "module Main exposing (..)\n\n\n"


def put(name, body):
    d = os.path.join(W, name)
    os.makedirs(os.path.join(d, "src"), exist_ok=True)
    open(os.path.join(d, "elm.json"), "w").write(ELM)
    open(os.path.join(d, "src", "Main.elm"), "w").write(H + body)


def w1(i):
    return (
        f"{{-| Definition {i}. -}}\nf{i} : a -> b -> a\nf{i} x _ =\n    -- keep the first argument\n    id x\n\n\n"
        f"g{i} =\n    \\a b -> f{i} (id a) b\n\n\nv{i} =\n    g{i} {i} \"s{i}\"\n"
    )


for n in (1000, 2000, 4000, 8000):
    put(f"w1-typical-{n}", "id x =\n    x\n\n\n" + "\n\n".join(w1(i) for i in range(n)))
for n in (100_000, 200_000, 400_000, 800_000):
    put(f"w2-longline-{n}", "k x =\n    x\n\n\nv =\n    k" + " 1" * n + "\n")
for n in (2000, 4000, 8000, 16000):
    put(
        f"w3-chain-{n}",
        "x0 =\n    1\n" + "".join(f"\n\nx{i} =\n    \\_ -> x{i - 1}\n" for i in range(1, n)),
    )
