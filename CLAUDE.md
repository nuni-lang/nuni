# CLAUDE.md

nuni: an Elm 0.19.1 compiler frontend in Rust, built milestone by milestone with
`/build-milestone`. Start every session by reading `docs/status.md` (where work stopped and
what is next), then `docs/architecture.md` and the current plan in `docs/milestones/`.

## Machine limits (this is the owner's desktop; an uncapped run crashed it)
- Wrap every build, test, fuzz run, benchmark or binary run:
  `systemd-run --user --scope -q -p MemoryMax=6G -p MemorySwapMax=0 timeout <secs> nice -n 19 ionice -c 3 <cmd>`
  (benchmarks: drop `nice`/`ionice`, keep the scope and the timeout).
- At most `-j 4` and `--test-threads=4`. One heavy job at a time, none while a subagent runs.
- `/tmp` is RAM: no large outputs there.
- Fresh oracle (Elm) builds can take 3 GiB each: run them with `--jobs 1`.
- Never delete anything under `~/.cache/nuni` (hours of oracle builds); tell subagents too.
- Do not change `parity/negative.toml` seeds or counts casually: new mutants need hundreds of
  Elm builds.

## Working agreements
- Work autonomously through the milestones and post short progress updates.
- Record Elm implementation accidents (not deliberate language decisions) in
  `docs/elm-legacy-decisions.md` without asking; they are revisited after parity.
- `docs/language-ideas.md` holds ideas for after parity, not decisions. No Elm packages are
  carried over; the corpus and Elm-specific code are deleted after formatter parity.
- Commit locally; push to `nuni-lang/nuni` (private) only when the owner asks.
- Benchmarks: `perf/README.md`. Commands: `README.md`.
- Elm 0.19.1's compiler source, for reading the rules nuni copies:
  `~/.cache/nuni/elm-compiler-0.19.1` (if missing: `git clone --depth 1 --branch 0.19.1
  https://github.com/elm/compiler` into a scratch directory; never run anything from it).
