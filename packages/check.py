#!/usr/bin/env python3
"""Tries the packages as others will get them, before they are published:

    python3 packages/check.py NUNI

Each is exported, as the last commit has it, to a repository in a temporary directory that git takes for the one at GitHub. Its tests
are run there, and the example of its README in a new project that got it as the README says.
"""

import os
import re
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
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

    def tried(name):
        """Its cache is its own, so that all can be tried at the same time."""
        own = env | {"XDG_CACHE_HOME": str(scratch / "cache" / name)}
        copy = scratch / "tests" / name
        run("git", "clone", "-q", repositories / name, copy, cwd=scratch, env=own)
        run(NUNI, "update", "--lock", cwd=copy, env=own)
        tests = run(NUNI, "test", cwd=copy, env=own).strip().splitlines()[-1]
        app = scratch / "apps" / name
        run(NUNI, "new", app, cwd=scratch, env=own)
        readme = (HERE / name / "README.md").read_text()
        added = [run(NUNI, "add", url, cwd=app, env=own).strip() for url in re.findall(r"^nuni add (\S+)", readme, re.M)]
        (app / "src/Main.nuni").write_text(re.search(r"```nuni\n(.*?)```", readme, re.S)[1])
        run(NUNI, "format", "--check", "src/Main.nuni", cwd=app, env=own)
        out = run(NUNI, "run", *(["--", "Ana"] if name == "cli" else []), cwd=app, env=own)
        return "\n    ".join([*added, tests, repr(out.strip())])

    with ThreadPoolExecutor(3) as pool:
        for result in pool.map(tried, versions):
            print(result)
