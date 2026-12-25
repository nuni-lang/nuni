#!/usr/bin/env python3
"""Compares grep, built from this directory, with the system's `grep -rnF` on a commit's text
files, then checks what the two do differently by design.

    python3 programs/grep/accept.py BINARY [COMMIT]
"""

import os
import signal
import subprocess
import sys
import tarfile
import tempfile
from collections import Counter
from pathlib import Path

BINARY = Path(sys.argv[1]).resolve()
COMMIT = sys.argv[2] if len(sys.argv) > 2 else "HEAD"
REPOSITORY = Path(__file__).resolve().parents[2]


def grep(*args, **options):
    return subprocess.run([BINARY, *args], capture_output=True, timeout=60, **options)


def is_plain(name, content):
    """Whether both programs read `content` as the same lines and show `name` alike."""
    if "\\" in name or not name.isprintable() or b"\r" in content or b"\0" in content:
        return False
    try:
        content.decode()
        return True
    except UnicodeDecodeError:
        return False


def extract(directory):
    """Writes the commit's plain files under `directory`: how many."""
    count = 0
    archive = subprocess.run(["git", "archive", COMMIT], cwd=REPOSITORY, capture_output=True, check=True)
    with tempfile.TemporaryFile(dir=".") as held:
        held.write(archive.stdout)
        held.seek(0)
        with tarfile.open(fileobj=held) as tar:
            for member in filter(tarfile.TarInfo.isfile, tar):
                content = tar.extractfile(member).read()
                if is_plain(member.name, content):
                    path = directory / member.name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(content)
                    count += 1
    return count


def same_lines_as_the_systems():
    files = extract(Path("repo"))
    for pattern in ["fold", "Task", "nuni", "no line holds this " + "text"]:
        system = subprocess.run(["grep", "-rnF", pattern, "repo"], capture_output=True)
        ours = grep(pattern, "repo")
        assert (ours.returncode, ours.stderr) == (system.returncode, b""), ours
        lines, wanted = (Counter(run.stdout.splitlines()) for run in (ours, system))
        assert lines == wanted, (list((lines - wanted).items())[:3], list((wanted - lines).items())[:3])
        print(f"{pattern!r}: {sum(lines.values())} lines in {files} files")


def standard_input():
    run = grep("ß", input="ß\r\nβ\nxß".encode())
    assert run.stdout.decode() == "(standard input):1:ß\n(standard input):3:xß\n", run


def named_pipe():
    run = grep("needle", "/dev/stdin", input=b"a needle\n")
    assert (run.returncode, run.stdout) == (0, b"/dev/stdin:1:a needle\n"), run


def constant_memory():
    with open("big", "wb") as big:
        for _ in range(512):
            big.write((b"x" * 127 + b"\n") * 512)
    run = grep("no match", "big", env={"NUNI_MEMORY": "16M"})
    assert (run.returncode, run.stdout, run.stderr) == (1, b"", b""), run


def problems():
    Path("bad").write_bytes(b"good\n\xff")
    run = grep("good", "bad", "missing")
    assert (run.returncode, run.stdout) == (2, b"bad:1:good\n"), run
    assert run.stderr == b"grep: missing: there is no such file or directory\n", run
    assert grep().returncode == 2
    with open("/dev/full", "wb") as full:
        run = subprocess.run([BINARY, "fold", "repo"], stdout=full, stderr=subprocess.PIPE, timeout=60)
    assert (run.returncode, run.stderr.count(b"No space left")) == (1, 1), run


def closed_pipes():
    for args, stream, status in [(["fold", "repo"], "stdout", -signal.SIGPIPE), (["fold", "missing"], "stderr", 2)]:
        reader, writer = os.pipe()
        os.close(reader)
        run = subprocess.run([BINARY, *args], **{stream: writer}, timeout=60)
        os.close(writer)
        assert run.returncode == status, (stream, run)


with tempfile.TemporaryDirectory(dir=BINARY.parent) as scratch:
    os.chdir(scratch)
    for check in [same_lines_as_the_systems, standard_input, named_pipe, constant_memory, problems, closed_pipes]:
        check()
        print(f"{check.__name__}: ok")
    os.chdir(REPOSITORY)
