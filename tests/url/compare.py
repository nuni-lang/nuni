#!/usr/bin/env python3
"""Compares `Url` with the URLs of Node, which are a browser's: compare.py NUNI [HOW MANY] [SEED].

Where nuni gives nothing the text has to be one of those it refuses on purpose (`refused`); where both give an address it has to be the same."""
import random, re, subprocess, sys, tempfile
from pathlib import Path

here = Path(__file__).resolve().parent
nuni, many = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 200_000
random.seed(int(sys.argv[3]) if len(sys.argv) > 3 else 1)
pick = random.choice

schemes = ["http", "https", "HTTP", "ws", "wss", "postgres", "x-y+z.1"]
hosts = ["example.org", "Example.ORG", "a", "a.b.", "1.2.3.4", "10.0.0.1", "[::1]", "[2001:DB8::0:1]", "[fe80::1]", "a_b", "x--y.de", "a1.2b", "localhost"]
odd_hosts = ["", "127.1", "0x7f.1", "1.2.3.4.5", "256.1.1.1", "a b", "é.de", "a%41", "[::1", "[1]", "a..b", "a!b", "01.2.3.4", "[::1%25lo]"]
ports = ["", "", "", ":", ":80", ":443", ":8080", ":0", ":65535", ":65536", ":08", ":x", ":-1", ":+1"]
users = ["", "", "", "", "ada@", "ada:pw@", ":@", ":pw@", "ada:@", "a b:c/d@"[:4] + "@", "a:b:c@", "é:%41@", "a@b@"]
parts = ["a", "b", "", ".", "..", "%2e", "%2E%2e", ".%2e", "a b", "é", "%zz", "%", "%41", "a:b", "a@b", "x\"<>`{}|^", "~!$&'()*+,;=", "...", ".a", "日本"]
queries = ["", "", "?", "?a=b", "?q=é ü&x", "?a?b/c", "?'\"<>`{}|", "?%zz&+"]
fragments = ["", "", "#", "#x", "#é <>`\"{}", "#a#b?c/d"]


def path(least=0):
    return "/".join(pick(parts) for _ in range(random.randint(least, 5)))


def whole():
    host = pick(hosts) if random.random() < 0.9 else pick(odd_hosts)
    return pick(schemes) + "://" + pick(users) + host + pick(ports) + pick(["", "/" + path()]) + pick(queries) + pick(fragments)


def link():
    return pick(["", "", "/", "//" + pick(hosts) + "/"]) + path() + pick(queries) + pick(fragments)


def refused(text):
    """What nuni wants to be written properly, and a browser guesses or allows."""
    rest = text.split("://", 1)[1] if re.match(r"^[A-Za-z][A-Za-z0-9+.-]*://", text) else None
    if rest is None:
        return True
    place = re.split(r"[/?#]", rest)[0].split("@")[-1]
    host = place[: place.index("]") + 1] if place.startswith("[") and "]" in place else place.split(":")[0]
    number = re.search(r"(^|\.)(\d+|0x[0-9a-fA-F]*)\.?$", host)
    plain = re.fullmatch(r"(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}", host)
    return host.strip(".") == "" or not re.fullmatch(r"[A-Za-z0-9._-]+|\[[0-9A-Fa-f:.]+\]", host) or bool(number and not plain)


questions = [("", whole()) if random.random() < 0.5 else (whole(), link()) for _ in range(many)]
lines = "".join(f"{base}\t{text}\n" for base, text in questions).encode()
node = """
let out = "";
for (const line of require("fs").readFileSync(0, "utf8").split("\\n").slice(0, -1)) {
  const [base, link] = line.split("\\t");
  try { out += (base ? new URL(link, base) : new URL(link)).href + "\\n"; } catch { out += "-\\n"; }
}
process.stdout.write(out);
"""
with tempfile.TemporaryDirectory() as folder:
    program = folder + "/answers"
    subprocess.run([nuni, "build", here / "Answers.nuni", "-o", program], check=True)
    ours = subprocess.run([program], input=lines, capture_output=True, check=True).stdout.decode().split("\n")[:-1]
theirs = subprocess.run(["node", "-e", node], input=lines, capture_output=True, check=True).stdout.decode().split("\n")[:-1]
assert len(ours) == len(theirs) == many



def usual(url):
    """The same but for what differs on purpose, or where Node leaves the standard: `^` in a path is encoded, a host is in lower case whatever
    the scheme, `.` and `..` always go, also after a part such as `.a`, and an empty query is not told apart."""
    head, mark, rest = url.partition("://")
    place, path, after = re.match(r"([^/?#]*)([^?#]*)(.*)", rest, re.S).groups()
    user, at, host = place.rpartition("@")
    done, names = [], path.split("/")[1:]
    for i, name in enumerate(names):
        dots = name.lower().replace("%2e", ".")
        if dots == "..":
            done = done[:-1]
        elif dots != ".":
            done.append(name)
        if dots in (".", "..") and i == len(names) - 1:
            done.append("")
    path = "/" + "/".join(done).replace("^", "%5E")
    return head + mark + user + at + host.lower() + path + re.sub(r"^\?(#|$)", r"\1", after)


wrong = refusals = 0
for (base, text), our, their in zip(questions, ours, theirs):
    # After a part such as `.a`, Node leaves `..` in the base as it is.
    if our == their or re.search(r"/\.a/([^?#]*/)?(\.|%2e){2}", base, re.I) or our != "-" != their and usual(our) == usual(their):
        continue
    target = text if re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:", text) else base.split(":")[0] + ":" + text if text.startswith("//") else base
    if our == "-" and (refused(target) or (base and refused(base))):
        refusals += 1
        continue
    wrong += 1
    if wrong <= 25:
        print(f"{base!r} {text!r}\n  nuni {our}\n  node {their}")
print(f"{many} addresses, {wrong} differences, {refusals} that nuni refuses on purpose")
sys.exit(wrong > 0)
