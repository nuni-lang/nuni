# CLAUDE.md

nuni: a language with Elm's syntax and types, compiled to native C, by a compiler in nuni. Start every session by reading `docs/status.md`,
then `docs/design.md`, whose first section is what the owner has settled.

## Machine limits (this is the owner's desktop; an uncapped run crashed it)
- Wrap every build, test, benchmark or binary run:
  `systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0 timeout <secs> nice -n 19 ionice -c 3 <cmd>`
  (benchmarks: drop `nice`/`ionice`, keep the scope and the timeout).
- At most `-j 4` and `--test-threads=4`. No measurements while something heavy runs.
- `/tmp` is RAM: no large outputs there.
- Never delete anything under `~/.cache/nuni`: besides what the compiler keeps there, it has hours of oracle builds.

## Working agreements
- nuni builds itself: `nuni-version` names the version that builds this source, and `.nuni/Main` is what comes out. Keep one that works beside it before a change of the compiler.
- The library and the runtime are read from their files, so a change there needs no build of `nuni`.
- Commit locally when the owner agrees; push only when the owner asks.
- What was measured goes to `docs/perf-log.md`, what was annoying in a real program to `docs/friction.md`.
