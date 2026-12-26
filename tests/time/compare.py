"""Compares the library's dates and zones with Python's: every day of the years from 1 to 9999, and every zone of the system
at each change from 1900 to 2100, a second before and after, by both of its clocks.
Usage: compare.py NUNI [ZONE...]."""

import bisect, datetime as d, os, struct, subprocess, sys, tempfile, zoneinfo

nuni, only = sys.argv[1], sys.argv[2:]
here = os.path.dirname(os.path.abspath(__file__))
where = tempfile.mkdtemp()
program = os.path.join(where, "answers")
subprocess.run([nuni, "build", os.path.join(here, "Answers.nuni"), "-o", program], check=True)

days = subprocess.run([program, "days"], capture_output=True, text=True, check=True).stdout.splitlines()
names = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"]
wrong = [(i, line) for i, line in enumerate(days, 1) if line != f"{d.date.fromordinal(i)} {names[(i - 1) % 7]}"]
print(len(days), "days,", len(wrong), "wrong", wrong[:3])

EPOCH = d.datetime(1970, 1, 1)
low, high = int((d.datetime(1900, 1, 1) - EPOCH).total_seconds()), int((d.datetime(2100, 1, 1) - EPOCH).total_seconds())


def offset(zone, n):
    return int((EPOCH + d.timedelta(seconds=n)).replace(tzinfo=d.timezone.utc).astimezone(zone).utcoffset().total_seconds())


def changes(zone):
    """By halves, between days: found by nothing but what Python answers."""
    step, found, before = 10 * 86400, [], offset(zone, low)
    for n in range(low + step, high, step):
        now = offset(zone, n)
        if now != before:
            a, b = n - step, n
            while b - a > 1:
                m = (a + b) // 2
                a, b = (m, b) if offset(zone, m) == before else (a, m)
            found.append((b, before, offset(zone, b)))
        before = now
    return found


def local(n):
    return (EPOCH + d.timedelta(seconds=n)).isoformat()


asked, expected = [], []
zones = only or sorted(z for z in zoneinfo.available_timezones() if z != "localtime")
for name in zones:
    zone = zoneinfo.ZoneInfo(name)
    asked.append("Z " + name)
    for at, before, after in changes(zone) or [(low, 0, 0)]:
        for n in (at - 1, at, at + 1, at + 40 * 86400):
            away = offset(zone, n)
            asked.append(f"I {n}")
            expected.append((name, asked[-1], f"{local(n + away)} {away}"))
        for clock in sorted({at + away + s for away in (before, after) for s in (-1, 0, 1)} | {at + (before + after) // 2}):
            wall = (EPOCH + d.timedelta(seconds=clock)).replace(tzinfo=zone)
            moments = sorted({clock - int(wall.replace(fold=f).utcoffset().total_seconds()) for f in (0, 1)})
            real = [n for n in moments if n + offset(zone, n) == clock]
            first = clock - int(wall.replace(fold=0).utcoffset().total_seconds())
            asked.append("L " + local(clock))
            expected.append((name, asked[-1], ["never", "once", "twice"][len(real)] + "".join(f" {n}" for n in real or [first])))
told = subprocess.run([program], input="\n".join(asked) + "\n", capture_output=True, text=True)
if told.returncode:
    sys.exit(told.stderr)
answers = [line for line in told.stdout.splitlines() if line]
wrong = [(*e, a) for e, a in zip(expected, answers) if e[2] != a]
print(len(zones), "zones,", len(expected), "questions,", len(answers), "answers,", len(wrong), "wrong")
for line in wrong[:12]:
    print(*line, sep=" | ")
sys.exit(bool(wrong) or len(answers) != len(expected))
