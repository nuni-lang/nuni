#!/usr/bin/env python3
"""Writes what the repository of a package holds, github.com/nuni-lang/NAME, to an empty or new directory:

    python3 packages/export.py NAME DIRECTORY

That is the package as the last commit here has it, with the licences, and with the packages it uses taken from their
repositories and not from the directories beside it. Nothing is committed or pushed.
"""

import re
import subprocess
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, check=True).stdout


def committed(path):
    return git("show", f"HEAD:{path}")


def from_repositories(manifest, versions):
    """`{ path = "../html" }` as `{ git = "https://github.com/nuni-lang/html", version = "0.1.0" }`."""

    def repository(found):
        name = found[1]
        if name not in versions:
            sys.exit(f"it uses {name}, which is not in published.toml")
        return f'git = "https://github.com/nuni-lang/{name}", version = "{versions[name]}"'

    text = re.sub(r'path = "\.\./([a-z0-9-]+)"', repository, manifest)
    tables = tomllib.loads(text)
    for table in ("dependencies", "dev-dependencies"):
        for name, source in tables.get(table, {}).items():
            if "path" in source:
                sys.exit(f"{name} is in a directory that nobody else has")
    return text


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    name, target = sys.argv[1], Path(sys.argv[2])
    versions = tomllib.loads(committed("packages/published.toml").decode())
    if name not in versions:
        sys.exit(f"{name} is not in published.toml")
    if target.exists() and any(p.name != ".git" for p in target.iterdir()):
        sys.exit(f"{target} is not empty")
    prefix = f"packages/{name}/"
    files = git("ls-tree", "-r", "-z", "--name-only", "HEAD", prefix).decode().split("\0")[:-1]
    contents = {path.removeprefix(prefix): committed(path) for path in files}
    if "README.md" not in contents:
        sys.exit(f"{name} has no README.md")
    contents["nuni.toml"] = from_repositories(contents["nuni.toml"].decode(), versions).encode()
    contents[".gitignore"] = b".nuni/\n"
    contents[".gitattributes"] = committed(".gitattributes").splitlines(keepends=True)[1]
    for licence in ("LICENSE-MIT", "LICENSE-APACHE"):
        contents[licence] = committed(licence)
    for path, content in contents.items():
        file = target / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(content)
    print(f"nuni/{name} {versions[name]}: {len(contents)} files from {git('rev-parse', '--short', 'HEAD').decode().strip()}")


main()
