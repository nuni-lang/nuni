import os, sys, shutil
W = sys.argv[1]; ELM = open(sys.argv[2]).read()
for k in (1, 2, 4, 8):
    d = os.path.join(W, f"mm-both-{k}x")
    if os.path.exists(d): shutil.rmtree(d)
    os.makedirs(os.path.join(d, "src")); open(os.path.join(d, "elm.json"), "w").write(ELM)
    n = 1000 * k; nm = 100 * k
    open(os.path.join(d, "src", "Big.elm"), "w").write("module Big exposing (..)\n\n\n" + "".join(f"v{i} =\n    {i}\n\n\n" for i in range(n)))
    for m in range(nm):
        open(os.path.join(d, "src", f"U{m}.elm"), "w").write(f"module U{m} exposing (..)\n\nimport Big\n\n\nu =\n    Big.v{m % n}\n")
    open(os.path.join(d, "src", "Main.elm"), "w").write("module Main exposing (main)\n\n" + "".join(f"import U{m}\n" for m in range(nm)) + "\n\nmain =\n    1\n")
