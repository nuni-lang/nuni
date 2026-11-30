# nuni

A compiler frontend for the Elm language, in Rust. It reproduces elm 0.19.1's verdicts first
(every module accepted or rejected, in the same phase) and is checked against the official
compiler on the whole package ecosystem; native code generation comes later.

**Status (parity done: milestone 6 closed; the elegance phase next, `docs/after-parity.md`):** every phase Elm
0.19.1 checks: the full syntax except GLSL (a lossless, error-recovering parser at about 5M
lines/s), imports, name resolution, type inference, exhaustiveness and the `main` checks,
matching elm 0.19.1 on the corpus (13,927 modules judged through every phase with every
definition's type compared, and 10,918 with every annotation removed), the negative suite and
the conformance tests. A file with a syntax error still reports its other errors. Those
tests, and a bank of 1,200 generated programs, also run with no oracle as a frozen suite
against the vendored elm/core and elm/json. A cold check of a project runs 8–18x faster than
the fastest official release with 15–40x less memory (`nuni_parity bench`). Plans:
`docs/architecture.md`, `docs/milestones/`; the language spec: `docs/spec/`.

## Build

```sh
cargo build --release        # the pinned nightly (rust-toolchain.toml)
cargo test --workspace       # oracle tests skip off Linux x86-64; NUNI_REQUIRE_ORACLE=1 forbids skips
cargo test -p nuni_suite      # nuni against every test's header: no oracle, the prelude in tests/prelude
```

## The CLI

```sh
nuni dump tokens File.elm    # every token, trivia included (they reproduce the file)
nuni dump cst File.elm       # the lossless syntax tree
nuni dump types File.elm     # inferred top-level types (--expressions: every expression's)
nuni check path/to/project   # every module of the elm.json project there, every phase (--through PHASE, --jobs N)
nuni --version               # and whether this is a release build
```

`NUNI_TIMINGS=1 nuni check DIR` prints where the time went, phase by phase, on stderr
(`perf/README.md`).

`nuni check` reads the dependencies' sources from `$ELM_HOME/0.19.1/packages` (`~/.elm` by
default), where `elm make` installs them. It judges every module under the source
directories, including ones no other module imports (Elm compiles only what its entry
points reach).

`nuni --help` describes the output formats, the exit codes and the limits.

## The parity harness

`nuni_parity` runs elm 0.19.1 offline (downloaded and verified on first use, run under
`unshare -rn`) and compares it with nuni. Run it from the repository root; its cache lives in
`$NUNI_CACHE` (default `~/.cache/nuni`).

```sh
nuni_parity run --project DIR [--through PHASE] [--elm-home DIR]   # one project, both sides
nuni_parity conformance                           # tests/conformance against both
nuni_parity freeze                                # write the oracle's answers into their headers
nuni_parity spec-coverage                         # every spec rule has a test
nuni_parity bank types 1 400                      # generate bank programs (tests/bank/README.md)
nuni_parity freeze tests/bank                     # write the oracle's answers into the bank
nuni_parity corpus snapshot|solve|fetch|build     # pin and build the corpus (hours, once)
nuni_parity corpus check | corpus report          # compare on the corpus; its yield
nuni_parity negative check                        # the negative suite, through every phase
nuni_parity negative check --record-mutants       # re-pin its mutants (parity/mutants.toml)
nuni_parity self-snapshot check [--set S]         # nuni's whole output against the baseline
nuni_parity self-snapshot record                  # re-record the baseline (a clean tree)
nuni_parity bench parse                           # lex+parse throughput on the corpus
nuni_parity bench setup                           # pinned releases, mega, homes (once, online)
nuni_parity bench [--project NAME]                # the speed and memory gate (parity/bench.toml)
```

At every elegance milestone's close (plan E1) the corpus, negative and self-snapshot checks run
from the gate profile, a release build with debug assertions and overflow checks
(`cargo build --release` is the default; it costs about 1.1x, `docs/perf-log.md` "E1 CP4"):

```sh
cargo build --profile gate -p nuni_parity        # target/gate/nuni_parity
target/gate/nuni_parity corpus check              # likewise negative check, self-snapshot check
tests/snapshot/check-plants.sh                   # each planted output change is reported
tests/replant/check.sh                           # each re-planted bug fails its test
cargo test --profile gate -p nuni_suite --test purity   # purity with the driver's assertions on
```

Both scripts run under the memory cap (CLAUDE.md); `check-plants.sh` needs a clean tree and a
recorded baseline.

A project for `run` is a directory with an `elm.json` whose dependencies are in the oracle's
home (seeded from `~/.elm/0.19.1`). The smallest application that Elm accepts lists
`elm/core` and `elm/json` (Elm requires the latter in every application):

```json
{
    "type": "application",
    "source-directories": ["src"],
    "elm-version": "0.19.1",
    "dependencies": {"direct": {"elm/core": "1.0.5", "elm/json": "1.1.3"}, "indirect": {}},
    "test-dependencies": {"direct": {}, "indirect": {}}
}
```

Known, deliberate differences from elm 0.19.1 are listed in `parity/ledger.toml`, each with
the conformance test that shows it.

Exit codes: 0 everything matched, 1 a mismatch (or a nuni internal error), 2 something could
not be compared or the command could not run.

## License

MIT OR Apache-2.0.
