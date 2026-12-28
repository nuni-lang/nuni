"""Compares how a file is laid out with how the Rust compiler does it.

    python3 tests/formats.py NUNI COMPILER FILE…

And the tree stays the same, and laying it out again changes nothing.
"""
import difflib
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from on_purpose import ON_PURPOSE


def output(program, text):
    done = subprocess.run([program, "format", "-"], input=text, capture_output=True)
    return done.returncode, done.stdout, done.stderr


def shape(text):
    """The kinds of the nodes, without their places."""
    with tempfile.NamedTemporaryFile(suffix=".nuni") as file:
        file.write(text)
        file.flush()
        done = subprocess.run([sys.argv[2], "syntax", file.name], capture_output=True)
        return re.sub(rb" \d+ \d+$", b"", done.stdout, flags=re.M)


def compare(file):
    with open(file, "rb") as opened:
        source = opened.read()
    code, wanted, message = output(sys.argv[1], source)
    our_code, found, our_message = output(sys.argv[2], source)
    if our_code == 0 and output(sys.argv[2], found)[1] != found:
        return f"{file}: laid out again, it is different"
    if our_code == 0 and shape(source) != shape(found):
        return f"{file}: the tree is another one"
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
    results = list(pool.map(compare, [file for file in sys.argv[3:] if Path(file).name not in ON_PURPOSE]))
different = [result for result in results if result not in ("same", "wrong", "skipped")]
print("\n".join(different[:12]))
print(f"{results.count('same')} the same, {results.count('wrong')} with a mistake, {results.count('skipped')} the Rust compiler cannot do, {len(different)} differ")
sys.exit(bool(different))
