# S5 adversarial workloads (milestone 2): python3 s5gen.py <workloads dir>
import os, sys
W = sys.argv[1]
ELM = open(os.path.join(W, "w1-typical-1000", "elm.json")).read()
H = "module Main exposing (..)\n\n\n"
def put(name, body):
    d = os.path.join(W, name); os.makedirs(os.path.join(d, "src"), exist_ok=True)
    open(os.path.join(d, "elm.json"), "w").write(ELM)
    open(os.path.join(d, "src", "Main.elm"), "w").write(H + body)
for k in (1, 2, 4, 8):
    # 500-deep nesting, in 125·k definitions
    put(f"s5-nest-{k}x", "".join(f"x{i} =\n    {'(' * 500}1{')' * 500}\n\n\n" for i in range(125 * k)))
    # one line of 1.25·k MB (10 MB at 8x); it wraps every 65,536 columns
    put(f"s5-line-{k}x", "k a =\n    a\n\n\nv =\n    k" + " 1" * (625_000 * k) + "\n")
    # an operator chain of 100,000·k terms
    put(f"s5-chain-{k}x", "x =\n    1" + "\n        + 1" * (100_000 * k) + "\n")
    # 1,000·k `else if` branches
    put(f"s5-elseif-{k}x", "f n =\n    if n == 0 then\n        0\n" + "".join(f"\n    else if n == {i} then\n        {i}\n" for i in range(1, 1000 * k)) + "\n    else\n        1\n")
    # a record of 5,000·k fields
    put(f"s5-record-{k}x", "r =\n    { f0 = 0\n" + "".join(f"    , f{i} = {i}\n" for i in range(1, 5000 * k)) + "    }\n")
    # a `case` of 20,000·k branches
    put(f"s5-case-{k}x", "f n =\n    case n of\n" + "".join(f"        {i} ->\n            {i}\n\n" for i in range(20_000 * k)) + "        _ ->\n            0\n")
