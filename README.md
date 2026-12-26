# nuni

A language with Elm's syntax and types, and type classes, compiled to native programs through C. Memory is managed by reference
counting (Perceus), without a garbage collector. It is for programs on servers and the command line: files, processes, TCP,
HTTP, JSON, SQLite and streams are in the library. There is no Elm Architecture, and compatibility with Elm is not a goal.

```elm
module Main exposing (main)

import Console
import Task exposing (Task)


main : Task String ()
main =
    Console.print "Hello"
```

## Build

```sh
cargo build --release        # the pinned nightly (rust-toolchain.toml); programs need a C compiler
target/release/nuni new hello && cd hello && nuni run
```

`nuni help` lists the commands: `new`, `run`, `build`, `check`, `test`, `bench`, `format`, `add`, `doc`, `explain`, `lsp`.

## Tests

```sh
cargo test --profile gate --workspace    # with the checks between the compiler's passes
```

## Documents

- [Status](docs/status.md): what works, how fast, and what is next.
- [Design](docs/design.md): what is settled and why. [Type classes](docs/classes.md), [`do`](docs/do.md),
  [lists](docs/list.md), [streams](docs/streams.md), [queues](docs/queue.md), [parallel work](docs/parallel.md).
- [Friction](docs/friction.md): what writing real programs showed.
- [Errors](docs/errors.md), [editors](docs/editors.md), [measurements](docs/perf-log.md) and the [specification](docs/spec).

The frontend was built for parity with Elm 0.19.1; that work, with its comparison against the official compiler, ends at the
tag `milestone-E4`.
