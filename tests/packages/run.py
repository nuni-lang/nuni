#!/usr/bin/env python3
"""Finds out whether a change of nuni breaks its packages, which have repositories of their own:

    python3 tests/packages/run.py NUNI DIRECTORY [NAME...]

Each, or those that are named, is taken from DIRECTORY/NAME, where it is cloned from GitHub if it is not there. Its tests are run, its format is checked, and the
example of its README is run in a new project. The CI of each package does the same with its own name (.github/actions/package).
"""

import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

NAMES = ["cli", "cron", "csv", "html", "log", "markdown", "parser", "postgres", "redis", "regex", "terminal", "toml", "uuid", "xml", "yaml"]
# The examples of these need a server, so they are only built.
SERVERS = ["postgres", "redis"]
NUNI, PLACE = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
CHOSEN = sys.argv[3:] or NAMES


def run(*args, cwd):
    done = subprocess.run([str(a) for a in args], cwd=cwd, capture_output=True, text=True, timeout=300)
    if done.returncode != 0:
        raise RuntimeError(f"{' '.join(map(str, args))} in {cwd}:\n{done.stdout}{done.stderr}")
    return done.stdout


def found(name):
    if not (PLACE / name).exists():
        run("git", "clone", "-q", "--depth", "1", f"https://github.com/nuni-lang/{name}", PLACE / name, cwd=PLACE)


def tried(name):
    package = PLACE / name
    tests = run(NUNI, "test", cwd=package).strip().splitlines()[-1]
    run(NUNI, "format", "--check", "src", "tests", cwd=package)
    with tempfile.TemporaryDirectory(dir=NUNI.parent) as scratch:
        app = Path(scratch) / "app"
        run(NUNI, "new", app, cwd=scratch)
        readme = (package / "README.md").read_text()
        for used in re.findall(r"^nuni add github.com/nuni-lang/(\S+)", readme, re.M):
            run(NUNI, "add", PLACE / used, cwd=app)
        (app / "src/Main.nuni").write_text(re.search(r"```nuni\n(.*?)```", readme, re.S)[1])
        run(NUNI, "format", "--check", "src/Main.nuni", cwd=app)
        run(NUNI, *(["build"] if name in SERVERS else ["run", "--", "Ana"] if name == "cli" else ["run"]), cwd=app)
    return tests


def reported(name):
    try:
        print(f"{name}: {tried(name)}", flush=True)
        return True
    except Exception as error:
        print(f"{name}: FAILED\n{error}", flush=True)
        return False


PLACE.mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(3) as pool:
    # Those that an example uses beside its own.
    list(pool.map(found, {*CHOSEN, *(["html"] if "markdown" in CHOSEN else [])}))
    results = list(pool.map(reported, CHOSEN))
sys.exit(not all(results))
