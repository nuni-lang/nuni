#!/usr/bin/env python3
"""Compares this front end with the Rust one: compare.py tokens|cst|types|expressions|problems [--damage SEED] [--phase NAME] [--jobs N] [PLACE...]

Without places it takes every .nuni file of the repository. With --damage each file is changed at a few places first, so
that most have errors. Both must print the same, problems included.

For types and expressions the places are programs, one file or a folder with a nuni.toml, and those with problems are left
out. Without places it takes the projects in programs/ and every file that is a program, but for modules with the name of
one of the library, which this front end does not know apart, and `doubling`, whose type is 2^30 long written out: the Rust
one keeps types that are the same once.

For problems the places are files, by default the conformance and bank programs of the phases after the text's, and
what counts is what `check` says is wrong with each, of one phase only with --phase NAME.  A table says how many of each kind are the same, missing and wrong. With --format human|short|json
the full output is compared too, for programs whose short reports agree in all phases.
"""

import argparse, collections, concurrent.futures, os, pathlib, random, re, shutil, subprocess, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RUST = os.environ.get("NUNI", ROOT / "target/gate/nuni")
NUNI = os.environ.get("NUNI_IN_NUNI", HERE / ".nuni/Main")
TALLY = collections.defaultdict(collections.Counter)
LEXICAL = {f"[syntax {n}]" for n in (1002, 1004, 1005, 1006, 1011, 1012, 1013, 1014, 1019)}
PIECES = """( ) [ ] { } , \\ _ -> => = | : :: .. . - -- {- -} {-| \" \"\"\" ' ' + ++ |> let in if then else case of do <- type alias
module exposing import as where class instance deriving port infix x X A.b A. 0x 0xF 01 1. 1.5 1e 1e5 \\n \\u{ é É 世""".split() + ["\n", "\n\n", "\n    ", " ", "  ", "\t", "\r", "\0", "\n  }"]


def damaged(data, rng):
    for _ in range(rng.randint(1, 4)):
        at = rng.randint(0, len(data))
        piece = rng.choice(PIECES).encode()
        kind = rng.randrange(5)
        if kind == 0:
            data = data[:at] + data[at + rng.randint(1, 12):]
        elif kind == 1:
            data = data[:at] + piece + data[at:]
        elif kind == 2:
            data = data[:at] + piece + data[at + len(piece):]
        elif kind == 3:
            end = at + rng.randint(1, 60)
            data = data[:at] + data[at:end] * 2 + data[end:]
        elif rng.random() < 0.2:
            data = data[:at] + bytes([rng.randrange(256)]) + data[at:]
        else:
            data = data[:at] + b" " * rng.randint(1, 8) + data[at:]
    return data


def output(command, what):
    done = subprocess.run(command, capture_output=True, timeout=60)
    problems = done.stderr.splitlines()
    if what == "tokens":
        problems = [p for p in problems if any(code.encode() in p for code in LEXICAL)]
    # How many � stand for broken bytes is not the same in the two libraries.
    return done.returncode, re.sub("�+".encode(), b"?", done.stdout), problems


def compare(what, path, seed, scratch):
    if seed is not None:
        data = damaged(pathlib.Path(path).read_bytes(), random.Random(f"{seed} {path}"))
        path = os.path.join(scratch, f"{abs(hash(path))}.nuni")
        pathlib.Path(path).write_bytes(data)
    rust = output([RUST, "dump", what, path], what)
    nuni = output([NUNI, what, path], what)
    if rust == nuni:
        if seed is not None:
            os.unlink(path)
        return path, bool(rust[2]), None
    for part, a, b in zip(("status", "output", "problems"), rust, nuni):
        if a != b:
            if part == "status":
                return path, True, f"status {a} and {b}"
            a, b = (x.splitlines() if part == "output" else x for x in (a, b))
            line = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            return path, True, f"{part} line {line + 1}: Rust {a[line:line + 1]}, nuni {b[line:line + 1]}"


def by_module(text):
    """The lines of each module after its line `module NAME`."""
    found = {}
    for line in text.decode().splitlines():
        if line.startswith("module ") and " : " not in line:
            lines = found[line[7:]] = []
        elif line:
            lines.append(line)
    return found


def compare_types(what, path):
    place = pathlib.Path(path)
    flags = ["--expressions"] if what == "expressions" else []
    rust = subprocess.run([RUST, "dump", "types", *flags, path], capture_output=True, timeout=60)
    folders = [f for f in (place / "src", place / "tests") if f.is_dir()] if place.is_dir() else []
    if rust.returncode or rust.stderr:
        return path, True, None
    if folders:
        packages = re.findall(r'path = "([^"]+)"', (place / "nuni.toml").read_text())
        folders += [place / package / "src" for package in packages]
    files = [str(f) for folder in folders for f in sorted(folder.rglob("*.nuni"))] or [path]
    try:
        nuni = subprocess.run([NUNI, "types", *flags, ROOT / "library", *files], capture_output=True, timeout=5)
    except subprocess.TimeoutExpired:
        return path, False, "takes more than 5 seconds"
    if nuni.returncode:
        return path, False, nuni.stderr.decode().strip() or f"status {nuni.returncode}"
    ours = by_module(nuni.stdout)
    if folders:
        theirs = by_module(rust.stdout)
    else:
        header = re.search(rb"^module\s+([\w.]+)", place.read_bytes(), re.M)
        theirs = {header.group(1).decode() if header else "Main": rust.stdout.decode().splitlines()}
    for module, lines in theirs.items():
        mine = ours.get(module, [])
        if what == "expressions":
            # Several can stand at one place, in no order that matters.
            lines, mine = sorted(lines), sorted(mine)
        if lines != mine:
            line = next((i for i, (a, b) in enumerate(zip(lines, mine)) if a != b), min(len(lines), len(mine)))
            wrong = sum(a != b for a, b in zip(lines, mine)) + abs(len(lines) - len(mine))
            return path, False, f"{module}: {wrong} lines, first {line + 1}:\n  Rust {lines[line:line + 1]}\n  nuni {mine[line:line + 1]}"
    return path, False, None, sum(map(len, theirs.values()))


def said(text, base, phase):
    """What is wrong by the lines of a check: file, line and column, the phase and code, and the message."""
    relative = os.path.relpath(base)
    lines = (line.removeprefix(str(base)).removeprefix(relative).lstrip("/") for line in text.splitlines())
    # A missing header is the project loader's to report: only that knows which module a file has to be.
    return sorted(line for line in lines if re.search(rf": (error|limit|note) \[{phase or ''}", line) and "[syntax 1010]" not in line)


def compare_format(format, place, files, rust, nuni):
    if format != "short":
        flag = ["--message-format", format]
        rust = subprocess.run([RUST, "check", *flag, place], capture_output=True, timeout=60)
        nuni = subprocess.run([NUNI, "problems", *flag, ROOT / "library", *files], capture_output=True, timeout=10)
    # Rust also lists each module's verdict on stdout in short mode.
    for stream in (["stderr"] if format == "short" else ["stdout", "stderr"]):
        a, b = getattr(rust, stream), getattr(nuni, stream)
        if a != b:
            a, b = a.splitlines(keepends=True), b.splitlines(keepends=True)
            line = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            return f"{stream} line {line + 1}: Rust {a[line:line + 1]}, nuni {b[line:line + 1]}"
    if rust.returncode != nuni.returncode:
        return f"status {rust.returncode} and {nuni.returncode}"


def compare_problems(phase, path, scratch, format, seed=None):
    """`path` is a file, or a folder `src` of a program, which is made a project for the Rust one."""
    place = base = pathlib.Path(path)
    if seed is not None and place.is_file():
        place = base = pathlib.Path(tempfile.mkdtemp(dir=scratch)) / "Main.nuni"
        place.write_bytes(damaged(pathlib.Path(path).read_bytes(), random.Random(f"{seed} {path}")))
    files = [str(place)]
    if place.is_dir():
        base = pathlib.Path(tempfile.mkdtemp(dir=scratch))
        (base / "nuni.toml").write_text('[project]\nname = "x"\n')
        shutil.copytree(place, base / "src")
        # The Rust project loader shortens paths below its working directory.
        base = base.relative_to(pathlib.Path.cwd()) if base.is_relative_to(pathlib.Path.cwd()) else base
        files = sorted(map(str, (base / "src").rglob("*.nuni")))
        place = base
    rust = subprocess.run([RUST, "check", "--message-format", "short", place], capture_output=True, text=True, timeout=60)
    theirs = said(rust.stderr, base, phase)

    nuni = subprocess.run([NUNI, "problems", ROOT / "library", *files], capture_output=True, text=True, timeout=10)
    ours = said(nuni.stderr, base, phase)
    crashed = nuni.returncode and not re.search(r": (error|limit|note) \[", nuni.stderr)
    if crashed:
        return path, True, f"nuni ends with {nuni.returncode}: {nuni.stderr[:300]}"
    counts = collections.Counter(theirs), collections.Counter(ours)
    missing, more = counts[0] - counts[1], counts[1] - counts[0]
    for part, lines in ("same", counts[0] & counts[1]), ("missing", missing), ("wrong", more):
        for line, count in lines.items():
            TALLY[re.search(r"\[(\w+ \d+)\]", line).group(1)][part] += count
    if not (missing or more) and "[syntax 1010]" not in rust.stderr:
        whole = format and (theirs or not phase) and said(rust.stderr, base, None) == said(nuni.stderr, base, None)
        if not whole:
            return path, bool(theirs), None
        return path, bool(theirs), compare_format(format, place, files, rust, nuni), 1
    told = [f"\n  Rust {line}" for line in missing] + [f"\n  nuni {line}" for line in more]
    return path, True, "".join(told)


def programs(files):
    """The files, but those of a program of several modules as its folder."""
    found = []
    for file in files:
        folder = file.split("/src/")[0] + "/src"
        place = folder if "/src/" in file and len(list(pathlib.Path(folder).rglob("*.nuni"))) > 1 else file
        if place not in found[-1:]:
            found.append(place)
    return found


def main():
    options = argparse.ArgumentParser()
    options.add_argument("what", choices=["tokens", "cst", "types", "expressions", "problems"])
    options.add_argument("--damage")
    options.add_argument("--phase", choices=["imports", "names", "types", "patterns", "main"])
    options.add_argument("--format", choices=["human", "short", "json"])
    options.add_argument("--jobs", type=int, default=4)
    options.add_argument("--show", type=int, default=10)
    options.add_argument("files", nargs="*")
    o = options.parse_intermixed_args()
    files = o.files or subprocess.run(["git", "ls-files", "*.nuni"], cwd=ROOT, capture_output=True, text=True).stdout.split()
    files = [str(ROOT / f) for f in files]
    typed = o.what in ("types", "expressions")
    if typed and not o.files:
        projects = {f.parent for f in ROOT.glob("programs/*/nuni.toml")}
        files = [str(p) for p in projects] + [f for f in files if not re.search("/(library|programs)/|/doubling|explicit-list/src/List|shadowed/src/Json/Decode", f)]
    if o.what == "problems" and not o.files:
        files = [f for f in files if re.search("/tests/(conformance|bank)/", f) and not re.search("/conformance/(lex|layout|grammar)/", f)]
        # What stands for a package of nuni's own may do more than a program: only the suite checks it.
        own = [str(f.parent) + "/" for f in ROOT.glob("tests/conformance/*/*/nuni.toml")]
        files = programs([f for f in files if not f.startswith(tuple(own))])
    scratch = tempfile.mkdtemp()
    with concurrent.futures.ThreadPoolExecutor(o.jobs) as pool:
        results = list(pool.map(lambda f: compare_problems(o.phase, f, scratch, o.format, o.damage) if o.what == "problems" else compare_types(o.what, f) if typed else compare(o.what, f, o.damage, scratch), files))
    wrong = [(path, difference) for path, _, difference, *_ in results if difference]
    for path, difference in wrong[: o.show]:
        print(f"{path}: {difference}")
    for kind, counts in sorted(TALLY.items()):
        print(f"{kind:14}" + "".join(f"{counts[part]:6} {part}" for part in ("same", "missing", "wrong")))
    if typed:
        print(f"{sum(lines for _, _, _, *same in results for lines in same)} types are the same")
    if o.what == "problems" and o.format:
        print(f"{sum(n for _, _, _, *compared in results for n in compared)} programs compared in {o.format} format")
    if not wrong or o.damage is None or o.what == "problems":
        shutil.rmtree(scratch)
    print(f"{len(results)} files, {sum(bad for _, bad, *_ in results)} with problems, {len(wrong)} differ")
    sys.exit(bool(wrong))


if __name__ == "__main__":
    main()
