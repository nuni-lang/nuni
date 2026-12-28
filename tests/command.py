"""Runs `compiler format` and `compiler check --fix` on files, and looks at what they print, how they end and what they change.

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
    given = given if isinstance(given, bytes) else given.encode()
    done = subprocess.run([COMPILER, "format", *arguments], input=given, capture_output=True, cwd=inside)
    out, message = done.stdout.decode(), done.stderr.decode()
    if (done.returncode, out) != (code, printed) or told not in message or bool(told) != bool(message):
        failed += 1
        print(f"format {' '.join(arguments)}: {done.returncode}, {out!r}, {message!r}")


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
    # The byte is wrong, and the character before it has two.
    expect(["-"], 1, "", "<stdin>:1:7", given=b'x = "\xc3\xa9\xff"\n')
    # Without the carriage return, `-.` would be one operator. So this cannot be laid out, and is refused.
    expect(["-"], 1, "", "The formatter is wrong", given=b"x = f -\r.y\n")
    expect(["--check", "-"], 1, "-\n", given="x=1\n")
    expect(["--check", "-"], 0, "", given="x = 1\n")
    expect(["-", "src"], 2, "", "standard input", inside=here)
    expect(["--fast"], 2, "", "--fast", inside=here)
    expect(["nothing"], 2, "", "nothing", inside=here)
    expect([], 2, "", "no project", inside="/")
    # A mistake in one file does not keep the others from being done.
    expect(["--check"], 1, "src/A.nuni\n", "src/B/D.nuni:1:6", inside=here)
    expect(["--check"], 1, f"{here.resolve()}/src/A.nuni\n", "D.nuni", inside=here / "src/B")
    expect(["--check", "src/.hidden", "src/G.txt", "src/.hidden/E.nuni"], 1, "src/.hidden/E.nuni\nsrc/G.txt\n", inside=here)
    expect([], 1, "", "D.nuni", inside=here)
    texts["src/A.nuni"] = "x = 1\n"
    expect(["src/A.nuni", "src/B/C.nuni"], 0, "", inside=here)
    for name, text in texts.items():
        if (here / name).read_text() != text:
            failed += 1
            print(f"{name} is wrong")

    # What is not used goes with its line. A comment stays, as only a person knows whether it is still needed.
    file = here / "Fix.nuni"
    head, rest = "module Main exposing (main)\n\n", "\n\nf : Dict Int Int -> B.Bytes\nf _ =\n    B.empty\n\n\nmain =\n    \"a\"\n"
    file.write_text(head + "import Dict exposing (Dict, empty)\nimport Set\nimport Bytes as B exposing (Bytes)\nimport Char exposing\n    ( isDigit -- why\n    )" + rest)
    for _ in range(2):
        subprocess.run([COMPILER, "check", "--fix", file], capture_output=True)
    # `B` is asked for by name and wins, so nothing uses `(..)`.
    won = here / "won"
    (won / "src").mkdir(parents=True)
    for name, text in {"nuni.toml": '[project]\nname = "won"\n', "src/A.nuni": "module A exposing (size)\n\nsize = 1\n", "src/B.nuni": "module B exposing (size)\n\nsize = 2\n",
                       "src/Main.nuni": "module Main exposing (main)\n\nimport B exposing (size)\nimport A exposing (..)\n\nmain = String.fromInt size\n"}.items():
        (won / name).write_text(text)
    subprocess.run([COMPILER, "check", "--fix", won], capture_output=True)
    if "import A" in (won / "src/Main.nuni").read_text() or "import B" not in (won / "src/Main.nuni").read_text():
        failed += 1
        print("check --fix:", (won / "src/Main.nuni").read_text())
    if file.read_text() != head + "import Dict exposing (Dict)\nimport Bytes as B\nimport Char exposing\n    ( isDigit -- why\n    )" + rest:
        failed += 1
        print("check --fix:", file.read_text())

print("the command is right" if not failed else f"{failed} are wrong")
sys.exit(bool(failed))
