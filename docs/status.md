# Status

nuni compiles to native programs for servers and the command line, and both kinds are written in it. How fast each part is,
and against what, is in the [performance log](perf-log.md); what was awkward is in [friction](friction.md).

**Works**

- The language: Elm's syntax and types, [type classes](classes.md) and [`do`](do.md).
- The library: files, processes, TCP, HTTP servers, JSON, SQLite, [streams](streams.md), shared state (`Cell`) and
  [queues](queue.md). `List` is [blocks of elements](list.md), `Dict` and `Set` are found by hashes and in no order.
- All cores: an HTTP server uses them by itself, a computation with [`List.parallelMap`](parallel.md),
  and a long one beside a server's requests with `Task.compute`.
- The tools, all in `nuni` (`nuni help`): `new`, `run`, `build`, `check --fix`, `test`, `bench`, `format`, `doc`, `explain`,
  `lsp` ([editors](editors.md)), and packages from directories and git.

**Programs in `programs/`**

- `compiler`: nuni's own front end in nuni, with the same messages as the Rust one on every test program, and on all but
  about one in 200 of those damaged at random (`compare.py`).
- `tally`: counts a site's visits, with a page of statistics. `links`: a service with sessions, on SQLite.
- `site`: makes a site of `docs/`. `grep`: finds text in files.

**In short**

- The 18 small programs take about as long as their Rust counterparts, `bench/compiler` about 1.6 times as long.
- An HTTP server answers about 126,000 requests/s on one core and 750,000 on 12.

**Open**

- An HTTP client, PostgreSQL.
  What needs C comes first: [the plan](native.md), of which `Crypto`, `Tls`, `Compress`, `Archive`, `Task.compute` and
  `File.watch` with its like are done.
- Endless recursion does not name its function. Unused imports are not reported.
