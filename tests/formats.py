"""Compares how a file is laid out with how the Rust compiler does it.

    python3 tests/formats.py NUNI COMPILER FILE…

And laying it out again changes nothing. That the tree stays the same is for the command itself to see.
"""
import difflib
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from on_purpose import ON_PURPOSE


def output(program, text):
    done = subprocess.run([program, "format", "-"], input=text, capture_output=True)
    return done.returncode, done.stdout, done.stderr


def compare(file):
    with open(file, "rb") as opened:
        source = opened.read()
    code, wanted, message = output(sys.argv[1], source)
    our_code, found, our_message = output(sys.argv[2], source)
    if our_code == 0 and output(sys.argv[2], found)[1] != found:
        return f"{file}: laid out again, it is different"
    if Path(file).name in ON_PURPOSE:
        return "other"
    if b"internal error" in message:
        return f"{file}: ended with {our_code}" if our_code else "skipped"
    if code != our_code:
        return f"{file}: ended with {our_code} and not {code}: {our_message[:200]}"
    if code != 0:
        return "wrong"
    if wanted == found:
        return "same"
    lines = difflib.unified_diff(wanted.decode().split("\n"), found.decode().split("\n"), "Rust", "here", lineterm="", n=2)
    return f"{file}:\n" + "\n".join(list(lines)[2:24])


with ThreadPoolExecutor(4) as pool:
    results = list(pool.map(compare, sys.argv[3:]))
different = [result for result in results if result not in ("same", "wrong", "other", "skipped")]
print("\n".join(different[:12]))
print(f"{results.count('same')} the same, {results.count('wrong')} with a mistake, {results.count('skipped')} the Rust compiler cannot do, {results.count('other')} other ones on purpose, {len(different)} differ")
sys.exit(bool(different))
