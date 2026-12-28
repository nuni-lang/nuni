#!/usr/bin/env python3
"""The compiler compiles itself, and what comes out does the same once more. Both times the program in C has to be the same.

    tests/itself.py COMPILER

That uses nearly all of the language on a program that is larger than any other test. It takes more than a minute, most of it for the compiler of C.
"""

import pathlib
import subprocess
import sys
import tempfile

import checked

HERE = pathlib.Path(__file__).resolve().parent.parent
# It finds the library from where it is, so it has to be where the other one is.
OUT = HERE / ".nuni/self"

with tempfile.TemporaryDirectory() as directory:
    first, second = f"{directory}/first.c", f"{directory}/second.c"
    subprocess.run([str(pathlib.Path(sys.argv[1]).resolve()), "translate", str(HERE), first], check=True, timeout=100)
    subprocess.run(["cc", "-std=c11", "-O1", "-foptimize-sibling-calls", "-w", "-pthread", "-fno-strict-aliasing", "-ffp-contract=off", "-I", str(checked.RUNTIME), first, "-o", str(OUT), "-static-libgcc", "-lm"], check=True, timeout=300)
    subprocess.run([str(OUT), "translate", str(HERE), second], check=True, timeout=100)
    same = pathlib.Path(first).read_bytes() == pathlib.Path(second).read_bytes()

print("It makes itself again" if same else "What it makes of itself is not what made it")
sys.exit(not same)
