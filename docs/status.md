# Status

nuni compiles to native programs for servers and the command line, and both kinds are written in it. How fast each part is,
and against what, is in the [performance log](perf-log.md); what was awkward is in [friction](friction.md).

**Works**

- The language: Elm's syntax and types, [type classes](classes.md) and [`do`](do.md).
- The library: files, processes, TCP, HTTP servers with [forms and cookies](web-pages.md) and [clients](http-client.md), JSON, SQLite, [streams](streams.md), [time](time.md), shared state (`Cell`) and
  [channels](channel.md). `List` is [blocks of elements](list.md), `Dict` and `Set` are found by hashes and in no order.
- All cores: an HTTP server uses them by itself, a computation with [`List.parallelMap`](parallel.md),
  and a long one beside a server's requests with `Task.compute`.
- The tools, all in `nuni` (`nuni help`): `new`, `run`, `build`, `check --fix`, `test`, `bench`, `format`, `doc`, `explain`,
  `lsp` ([editors](editors.md)), and packages from directories and git.

**Packages, each in a repository of its own in [nuni-lang](https://github.com/nuni-lang)**

- `html`: pages, written as in Elm, and [a parser](html-parser.md) that reads HTML as browsers do. `csv`, `toml`, `yaml`, `xml` and `markdown`: see [formats](parsers.md). [`cli`](cli.md): the arguments of a program and its `--help`.
- [`postgres`](postgres.md) and `redis`: clients of the two databases, written in nuni alone.

**In short**

- The 18 small programs take about as long as their Rust counterparts, `bench/compiler` about 1.6 times as long.
- An HTTP server answers about 126,000 requests/s on one core and 750,000 on 12.

**The compiler**

- It is written in nuni, in `src`, and builds itself. The one in Rust was removed in December 2026: [the switch](switch.md) says how, and [the plan](compiler.md) what it was held against.

**Open**

- Files in forms, live events for the client, HTTPS in the server.
  What needed C is done: [the plan](native.md), and so are [time and specific types](time.md).
- ARM. Up to `0.1.0-alpha.4` it was tested and published too; since then it is x86-64 only, for as long as nuni is in alpha. Nothing in the compiler or the runtime was
  removed for it. Before it comes back: on 2026-12-29 the tests of the runtime in C, with checks, did not end within a minute there, and nobody looked why.
