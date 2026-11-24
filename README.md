# nuni

A compiler frontend for the Elm language, in Rust. It reproduces elm 0.19.1's verdicts first
(every module accepted or rejected, in the same phase) and is checked against the official
compiler on the whole package ecosystem; native code generation comes later.

**Status (milestone 2):** the full 0.19.1 syntax except GLSL — a lossless, error-recovering
parser at about 5M lines/s — matching elm 0.19.1 on all 13,988 corpus modules and the syntax
negative suite. Names and types cover only literals, variables, lambdas and calls so far
(milestones 3–4). Plans: `docs/architecture.md`, `docs/milestones/`; the language spec:
`docs/spec/`.

## Build

```sh
cargo build --release        # the pinned nightly (rust-toolchain.toml)
cargo test --workspace       # oracle tests skip off Linux x86-64; NUNI_REQUIRE_ORACLE=1 forbids skips
```

## The CLI

```sh
nuni dump tokens File.elm    # every token, trivia included (they reproduce the file)
nuni dump cst File.elm       # the lossless syntax tree
nuni dump types File.elm     # inferred top-level types (milestone 1 subset)
nuni check path/to/project   # every module of the elm.json project there (--through PHASE)
```

`nuni --help` describes the output formats, the exit codes and the limits.

## The parity harness

`nuni_parity` runs elm 0.19.1 offline (downloaded and verified on first use, run under
`unshare -rn`) and compares it with nuni. Run it from the repository root; its cache lives in
`$NUNI_CACHE` (default `~/.cache/nuni`).

```sh
nuni_parity run --project DIR [--through PHASE]   # one project, both sides
nuni_parity conformance                           # tests/conformance against both
nuni_parity spec-coverage                         # every spec rule has a test
nuni_parity corpus snapshot|solve|fetch|build     # pin and build the corpus (hours, once)
nuni_parity corpus check | corpus report          # compare on the corpus; its yield
nuni_parity negative check                        # the syntax negative suite
nuni_parity bench parse                           # lex+parse throughput on the corpus
```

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

Exit codes: 0 everything matched, 1 a mismatch (or a nuni internal error), 2 something could
not be compared or the command could not run.

## License

MIT OR Apache-2.0.
