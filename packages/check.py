#!/usr/bin/env python3
"""Tries the packages as others will get them, before they are published:

    python3 packages/check.py NUNI

Each is exported, as the last commit has it, to a repository in a temporary directory that git takes for the one at GitHub. Its tests
are run there, and the example of its README in a new project that got it with `nuni add`.
"""

import os
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
NUNI = Path(sys.argv[1]).resolve()


def run(*args, cwd, env=None):
    done = subprocess.run([str(a) for a in args], cwd=cwd, env=env, capture_output=True, text=True, timeout=100)
    if done.returncode != 0:
        sys.exit(f"{' '.join(map(str, args))} in {cwd}:\n{done.stdout}{done.stderr}")
    return done.stdout


with tempfile.TemporaryDirectory(dir=NUNI.parent) as scratch:
    scratch = Path(scratch)
    repositories = scratch / "repositories"
    env = os.environ | {
        "XDG_CACHE_HOME": str(scratch / "cache"),
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_COUNT": "1",
        "GIT_CONFIG_KEY_0": f"url.file://{repositories}/.insteadOf",
        "GIT_CONFIG_VALUE_0": "https://github.com/nuni-lang/",
    }
    versions = tomllib.loads((HERE / "published.toml").read_text())
    who = ["-c", "user.name=check", "-c", "user.email=check@localhost"]
    for name, version in versions.items():
        place = repositories / name
        run(sys.executable, HERE / "export.py", name, place, cwd=scratch)
        run("git", "init", "-q", cwd=place, env=env)
        run("git", "add", "-A", cwd=place, env=env)
        run("git", *who, "commit", "-qm", version, cwd=place, env=env)
        run("git", "tag", f"v{version}", cwd=place, env=env)
    for name in versions:
        copy = scratch / "tests" / name
        run("git", "clone", "-q", repositories / name, copy, cwd=scratch, env=env)
        run(NUNI, "update", "--lock", cwd=copy, env=env)
        tests = run(NUNI, "test", cwd=copy, env=env).strip().splitlines()[-1]
        app = scratch / "apps" / name
        run(NUNI, "new", app, cwd=scratch, env=env)
        added = run(NUNI, "add", f"github.com/nuni-lang/{name}", cwd=app, env=env).strip()
        example = re.search(r"```nuni\n(.*?)```", (HERE / name / "README.md").read_text(), re.S)[1]
        (app / "src/Main.nuni").write_text(example)
        run(NUNI, "format", "--check", "src/Main.nuni", cwd=app, env=env)
        out = run(NUNI, "run", *(["--", "Ana"] if name == "cli" else []), cwd=app, env=env)
        print(f"{added}\n    {tests}\n    {out.strip()!r}")
