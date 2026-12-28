#!/usr/bin/env python3
"""Builds the programs in `nuni/tests`, which use all of the library, and looks whether each prints what is in the file `.out` beside it.

    tests/library.py COMPILER [NAME...]

It takes some minutes. They are compiled with the checks of the compiler of C and of the runtime, which find an object that is used after it is freed, or never freed.
Those in `host` work with files, processes and the network. A few of them need a server or a terminal of their own, and are not run here.
"""

import os
import pathlib
import socket
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

CASES = pathlib.Path(__file__).resolve().parent.parent.parent / "nuni/tests"
# Where this compiler is right all the same.
ON_PURPOSE = {"eval_order": "in which order values of a module are computed that do not need each other is not specified"}
NEEDS_MORE = {"Client", "Tls", "TlsShared", "TcpShared", "Contended", "Silent", "Input", "Terminal", "Server", "ComputeServer", "Lanes", "Signal", "Cores", "Busy"}
# These wait for an optimization. Until then they need a deep stack or very much time.
WAITS = {"LongLists", "Traversal", "Circles", "Exact", "ParallelLimits", "Moved"}
# Their file has what they say on the standard error.
TELLS = {"ParallelLog", "ParallelTodo", "ParallelExit", "ParallelForever"}
# What a program reads, and what it is given.
READS = {"JsonTexts": (CASES / "host/JsonTexts.txt").read_bytes(), "Repeat": b"one\ntwo\n", "Files": b"one\r\ntwo\n\nstop\nrest \xff\nend", "Watching": b"no terminal\n", "Transfer": b"skip\nabcdef"}
NEEDS_PORT = {"Network", "Sockets", "Bodies", "Forms", "Transfer", "Cells", "Channels"}

compiler = str(pathlib.Path(sys.argv[1]).resolve())


def free_port():
    with socket.socket() as one:
        one.bind(("127.0.0.1", 0))
        return str(one.getsockname()[1])


def arguments(name):
    return ["files", "é"] if name == "Files" else [free_port()] if name in NEEDS_PORT else []


def case(file, directory):
    here = pathlib.Path(directory) / file.parent.name / file.stem
    (here / "files").mkdir(parents=True)
    out = str(here / file.stem)
    done = subprocess.run([compiler, "build", "--checked", str(file), out], capture_output=True, text=True, timeout=300)
    if done.returncode:
        return "not built: " + (done.stdout + done.stderr)[:600]
    env = {**os.environ, "NUNI_TEST": "yes", "NUNI_MEMORY": "128M" if file.stem == "Chains" else "256M"}
    try:
        done = subprocess.run([out, *arguments(file.stem)], input=READS.get(file.stem, b""), capture_output=True, timeout=60, cwd=here, env=env)
    except subprocess.TimeoutExpired:
        return "it does not end"
    said = done.stdout
    if file.stem in TELLS:
        said += b"".join(line for line in done.stderr.splitlines(True) if line.strip() and not line.startswith((b"  in ", b"  from ")))
    if done.returncode:
        # How a program stops is told in two lines after what it printed. In `host`, what it says of it has a file of its own.
        said += (b"" if file.parent.name == "host" else done.stderr.split(b"\n")[0] + b"\n") + b"exit %d\n" % done.returncode
    wanted = file.with_suffix(".out").read_bytes()
    if said != wanted:
        at = next((i for i, (one, other) in enumerate(zip(said, wanted)) if one != other), min(len(said), len(wanted)))
        return f"it ends with {done.returncode}, and prints\n{said[max(0, at - 60):at + 200]!r} instead of\n{wanted[max(0, at - 60):at + 200]!r}\n{done.stderr[:1500].decode(errors='replace')}"
    return None


if __name__ == "__main__":
    files = [file for part in ("run", "core", "host") for file in sorted((CASES / part).glob("*.nuni")) if file.with_suffix(".out").exists()]
    files = [file for file in files if (file.stem in sys.argv[2:] if sys.argv[2:] else file.stem not in ON_PURPOSE.keys() | NEEDS_MORE | WAITS)]
    with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor(4) as pool:
        results = list(zip(files, pool.map(lambda file: case(file, directory), files)))
    wrong = [(file.stem, said) for file, said in results if said]
    for name, said in wrong:
        print(f"-- {name}\n{said}")
    print(f"{len(results) - len(wrong)} of {len(results)} right" + ("" if sys.argv[2:] else f", and {len(WAITS)} wait for an optimization"))
    sys.exit(bool(wrong))
