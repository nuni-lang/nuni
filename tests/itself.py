#!/usr/bin/env python3
"""The compiler compiles itself, and what comes out does the same once more. Both times the program in C has to be the same.

    tests/itself.py COMPILER

That uses nearly all of the language on a program that is larger than any other test. It takes more than a minute, most of it for the compiler of C.
"""

import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent.parent
# It finds the library from where it is, so it has to be where the other one is.
OUT = HERE / ".nuni/self"

with tempfile.TemporaryDirectory() as directory:
    second = f"{directory}/second.c"
    subprocess.run([str(pathlib.Path(sys.argv[1]).resolve()), "build", str(HERE), str(OUT)], check=True, timeout=300)
    subprocess.run([str(OUT), "translate", str(HERE), second], check=True, timeout=100)
    same = OUT.with_suffix(".c").read_bytes() == pathlib.Path(second).read_bytes()

print("It makes itself again" if same else "What it makes of itself is not what made it")
sys.exit(not same)
