# nuni

[![CI](https://github.com/nuni-lang/nuni/actions/workflows/ci.yml/badge.svg)](https://github.com/nuni-lang/nuni/actions/workflows/ci.yml)

A small functional language for servers and command-line programs. It has [Elm](https://elm-lang.org)'s syntax and types, and compiles to
native code through C, without a garbage collector.

```elm
module Main exposing (main)

import Http exposing (Request, Response)
import Net
import Size
import Task exposing (Task)


type alias Order =
    { item : String, count : Int, note : Maybe String }


main : Task String ()
main =
    Http.serve { host = "127.0.0.1", port = 8000, limit = 10000 } respond
        |> Task.mapError Net.errorToString


respond : Request -> Task Never Response
respond request =
    case ( request.method, Http.segments request ) of
        ( Http.Get, [ "hello", name ] ) ->
            Task.succeed (Http.text ("Hello, " ++ name ++ "!"))

        ( Http.Post, [ "orders" ] ) ->
            Http.readJson (Size.kilobytes 64) request
                |> Task.map confirm
                |> Task.onError Task.succeed

        _ ->
            Task.succeed (Http.status 404)


confirm : Order -> Response
confirm order =
    Http.json { order | count = max 1 order.count }
```

`Order` is a plain record: its JSON is read and written from its type, and a body that does not fit is answered with a 400 that says why.
No `null`, no exceptions, and the compiler finds the cases you forgot.

> **nuni is in alpha.** It runs on Linux only, and the language and its library still change from one version to the next.

## What it has

- **Elm's core**: type inference, records, custom types, pattern matching and friendly errors. Beyond Elm: type classes, `do`, and `{ name }` for `{ name = name }`.
- **Native programs**: memory is managed by reference counting ([Perceus](https://www.microsoft.com/en-us/research/publication/perceus-garbage-free-reference-counting-with-reuse/)),
  and a value that nobody else has is changed in place. No collector stops the program.
- **A library for real work**: files, processes, TCP, UDP, TLS, HTTP servers, JSON, SQLite, compression, archives, cryptography, dates and
  time zones.
- **Streams everywhere**: a file, a request or a program's output of any size goes through in little memory.
- **All cores**: an HTTP server uses them by itself, and `List.parallelMap` is `List.map` on all of them.
- **One tool**: `nuni` builds, tests, formats, measures, documents, manages packages and serves editors.

Counting the errors in a compressed log of any size:

```elm
main : Task String ()
main =
    do
        errors <-
            File.stream (Path.from "access.log.gz")
                |> Stream.mapError File.errorToString
                |> Compress.decompressing Compress.gzip Compress.errorToString
                |> Stream.lines
                |> Stream.filter (String.contains " 500 ")
                |> Stream.fold (\_ count -> count + 1) 0
        Console.print (String.fromInt errors ++ " errors")
```

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/nuni-lang/nuni/master/install.sh | bash
```

This puts the newest `nuni` in `~/.local/bin`; run it again for a newer one. It needs a C compiler to build programs (gcc is what it is
tested with), and a Linux with glibc 2.34 or newer, such as Ubuntu 22.04, Debian 12 or Fedora 35, on x86-64 or ARM.

<details>
<summary>From source</summary>

With [Rust](https://rustup.rs); `rust-toolchain.toml` says which version, and rustup fetches it.

```sh
git clone https://github.com/nuni-lang/nuni
cd nuni
rustup toolchain install
cargo install --path crates/nuni --locked
```

</details>

Then:

```sh
nuni new hello
cd hello
nuni run
```

| Command | What it does |
| --- | --- |
| `nuni run`, `nuni build --release` | runs a program, or makes the fastest one it can |
| `nuni check --fix` | finds errors, and fixes those with one answer |
| `nuni test`, `nuni bench` | runs the tests and benchmarks |
| `nuni format` | lays out the code in the one style there is |
| `nuni add`, `remove`, `update`, `tree` | packages, from directories and git |
| `nuni doc List.map`, `nuni explain` | the library's documentation, and what an error means |
| `nuni lsp` | the language server |

For Zed there is [an extension](https://github.com/nuni-lang/zed-nuni), for Helix and others
[a Tree-sitter grammar](https://github.com/nuni-lang/tree-sitter-nuni): [how to set up an editor](docs/editors.md).

## How fast it is

The goal is C and Rust, and never slower than Go. On a Ryzen 9 5900X:

- 18 small programs take about as long as the same ones in Rust. A larger one, a small compiler, takes about 1.6 times as long.
- An HTTP server answers about 126,000 requests per second on one core and 750,000 on 12.
- Reading 210 MB of rows, splitting and summing them takes 185 ms in 4.7 MB of memory; 225 ms in Rust, 444 ms in Go.
- It is not always so: 100 million numbers through four stages of a stream take 495 ms, where a loop in Rust takes 19.

[All measurements](docs/perf-log.md), the slow ones too, and how to repeat them.

## Written in nuni

In [`programs`](programs): [`compiler`](programs/compiler), nuni's own front end in nuni; [`tally`](programs/tally), a self-hosted counter
of a site's visits; [`links`](programs/links), a service with sessions on SQLite; [`watch`](programs/watch), which tells a webhook when a site is down;
[`site`](programs/site), which makes a site of these documents; and [`grep`](programs/grep).

## Documents

- [Status](docs/status.md): what works and what is next.
- [Design](docs/design.md): what is settled and why. [Type classes](docs/classes.md), [`do`](docs/do.md), [lists](docs/list.md),
  [streams](docs/streams.md), [queues](docs/queue.md), [parallel work](docs/parallel.md), [time](docs/time.md).
- [Specification](docs/spec) and [errors](docs/errors.md).
- [Friction](docs/friction.md): what was awkward in real programs.

## Contributing

Bug reports are welcome, best with a program that shows the bug: [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

[MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), as you like. The syntax, the types and part of the library come from Elm, whose
licence is in [`library/core/LICENSE`](library/core/LICENSE); the C libraries in [`runtime/vendor`](runtime/vendor) have their own. `nuni licenses` prints them all.

nuni is not part of the Elm project, and being compatible with it is not a goal.
