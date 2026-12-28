"""Runs `compiler format` on files, and looks at what it prints, how it ends and what it changes.

    python3 tests/command.py COMPILER
"""
import subprocess
import sys
import tempfile
from pathlib import Path

COMPILER = str(Path(sys.argv[1]).resolve())
failed = 0


def expect(arguments, code, printed, told="", given="", inside="."):
    global failed
    done = subprocess.run([COMPILER, "format", *arguments], input=given, capture_output=True, text=True, cwd=inside)
    if (done.returncode, done.stdout) != (code, printed) or told not in done.stderr or bool(told) != bool(done.stderr):
        failed += 1
        print(f"format {' '.join(arguments)}: {done.returncode}, {done.stdout!r}, {done.stderr!r}")


with tempfile.TemporaryDirectory() as directory:
    here = Path(directory)
    texts = {
        "nuni.toml": "", "src/A.nuni": "x=1\n", "src/B/C.nuni": "x = 1\n", "src/B/D.nuni": "x = (\n",
        "src/.hidden/E.nuni": "x=1\n", "src/B/.F.nuni": "x=1\n", "src/G.txt": "x=1\n", "other/H.nuni": "x=1\n",
    }
    for name, text in texts.items():
        (here / name).parent.mkdir(parents=True, exist_ok=True)
        (here / name).write_text(text)
    (here / "src/link").symlink_to(here / "other")

    expect(["-"], 0, "x = 1\n", given="x=1\n")
    expect(["-"], 1, "", "<stdin>:1:1", given="")
    expect(["-"], 1, "", "<stdin>:1:6", given="x = (\n")
    expect(["--check", "-"], 1, "-\n", given="x=1\n")
    expect(["--check", "-"], 0, "", given="x = 1\n")
    expect(["-", "src"], 2, "", "standard input", inside=here)
    expect(["--fast"], 2, "", "--fast", inside=here)
    expect(["nothing"], 2, "", "nothing", inside=here)
    expect([], 2, "", "no project", inside="/")
    # A mistake in one file does not keep the others from being done.
    expect(["--check"], 1, "src/A.nuni\n", "src/B/D.nuni:1:6", inside=here)
    expect(["--check"], 1, f"{here.resolve()}/src/A.nuni\n", "D.nuni", inside=here / "src/B")
    expect(["--check", "src/.hidden", "src/G.txt"], 1, "src/.hidden/E.nuni\nsrc/G.txt\n", inside=here)
    expect([], 1, "", "D.nuni", inside=here)
    texts["src/A.nuni"] = "x = 1\n"
    expect(["src/A.nuni", "src/B/C.nuni"], 0, "", inside=here)
    for name, text in texts.items():
        if (here / name).read_text() != text:
            failed += 1
            print(f"{name} is wrong")

print("the command is right" if not failed else f"{failed} are wrong")
sys.exit(bool(failed))
