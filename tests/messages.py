#!/usr/bin/env python3
"""What a person reads about a mistake: for each program in tests/messages the words are in the file `.txt` beside it.

    tests/messages.py COMPILER [--accept]

With `--accept` the files get what the compiler says now. Then read them, as nobody else will before the people who need them.
"""

import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent / "messages"
compiler = str(pathlib.Path(sys.argv[1]).resolve())

wrong = 0
files = sorted(HERE.glob("*.nuni"))
for file in files:
    said = subprocess.run([compiler, "check", file.name], cwd=HERE, capture_output=True, text=True, timeout=30).stdout
    expected = file.with_suffix(".txt")
    if "--accept" in sys.argv:
        expected.write_text(said)
    elif said != expected.read_text():
        wrong += 1
        print(f"-- {file.name} says something else than it did")
        subprocess.run(["diff", str(expected), "-"], input=said, text=True)
print(f"{len(files) - wrong} of {len(files)} say what they should")
sys.exit(bool(wrong))
