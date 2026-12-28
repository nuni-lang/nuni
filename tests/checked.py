"""Compiles a program in C with the checks of the compiler of C and of the runtime. They find an object that is used after it is freed, or never freed."""

import pathlib
import subprocess

RUNTIME = pathlib.Path(__file__).resolve().parent.parent.parent / "nuni" / "runtime"
FLAGS = "-std=c11 -O1 -g -w -pthread -fno-strict-aliasing -fsanitize=address,undefined -fno-sanitize-recover=all -DNUNI_CHECK".split()


def compile(source, out):
    """What the compiler of C has against it, or None."""
    done = subprocess.run(["cc", *FLAGS, "-I", str(RUNTIME), source, "-o", out, "-lm"], capture_output=True, text=True, timeout=120)
    return done.stderr if done.returncode else None
