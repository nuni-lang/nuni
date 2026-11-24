import os, sys, shutil
W = sys.argv[1]; ELM = open(sys.argv[2]).read()
for k in (1, 2, 4, 8):
    d = os.path.join(W, f"mm-bigiface-{k}x")
    if os.path.exists(d): shutil.rmtree(d)
    os.makedirs(os.path.join(d, "src")); open(os.path.join(d, "elm.json"), "w").write(ELM)
    n = 2000 * k
    open(os.path.join(d, "src", "Big.elm"), "w").write("module Big exposing (..)\n\n\n" + "".join(f"v{i} =\n    {i}\n\n\n" for i in range(n)))
    for m in range(200):
        open(os.path.join(d, "src", f"U{m}.elm"), "w").write(f"module U{m} exposing (..)\n\nimport Big\n\n\nu =\n    Big.v{m}\n")
    open(os.path.join(d, "src", "Main.elm"), "w").write("module Main exposing (main)\n\n" + "".join(f"import U{m}\n" for m in range(200)) + "\n\nmain =\n    1\n")
