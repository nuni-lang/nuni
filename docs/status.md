# Status

The server half works: `main : Task String ()`, files, processes, TCP and HTTP, written in Elm on `runtime/src/host.c`.

- Tests: run them with `--profile gate`, which keeps the checks between passes on. Last complete run: all pass.
- Real programs: `bench/compiler` (a compiler in Elm, Rust and Go) takes about 1.6x Rust's time and memory, less of both
  than Go. The HTTP server answers about 126,000
  requests/s on one core in 5 MB and 750,000 on 12 in 29 MB, and uses every core it may.
- Small programs, `bench/run.py`: 0.93x Rust's time before the latest changes, which take about 9 % off.
- [Streams](streams.md) (`Stream`, `Sink`) for files, connections, standard input and output, programs, rows of a query
  and HTTP bodies both ways. 210 MB of rows split, parsed and summed: 185 ms (Go 444, Rust 225 to 334), in 5 MB.
- `List` is the only sequence type, stored as blocks: see [Lists as blocks](list.md).
- `Cell` shares state between requests: a counter 700,000 requests/s on 12 cores (Go 330,000, hyper 300,000), a
  dictionary of 10,000 with 5 % changes 790,000 (340,000, 306,000).
- JSON (`Json.Decode`, `Json.Encode`): against serde_json even in decoding large files, 1.5 times its time for small
  ones, and 1.1 to 2.3 times to write; 1.7 to 2.9 times as fast as Go. A service that reads and writes a record:
  625,000 requests/s on 12 cores (hyper and serde 340,000, Go 157,000).
- [Type classes](classes.md): `class`, `instance` and `deriving`; they replace `comparable`, `number` and `appendable`, and
  the 18 programs run as fast as before. `Json.encode` and `Json.decode` need no encoder or decoder.
- [`do`](do.md): steps one after another, for `Task`, `Result`, `Maybe`, decoders and types of one's own (class `Chain`).
- SQLite (`Sqlite`, `Sqlite.Decode`, `Sqlite.Encode`): 49,000 durable inserts/s from 512 tasks at once, 960 from one;
  670,000 reads of a row/s. `programs/links`, a service on it with sessions and JSON, against the same in Go
  (net/http, go-sqlite3) and Rust (axum, rusqlite) on 12 cores: 231,000 lists/s (45,000, 34,000), 15,000 new links/s
  (890, 940). The others commit each write alone. On one core Rust lists faster (35,800 to 31,300/s).
- [`List.parallelMap`](parallel.md) is `List.map` on all cores: a compiler over 200 files is 5.3 times as fast on 12 cores
  (Rust with rayon 4.7, Go 3.0). Programs without it run as before.
- An HTTP server told to stop answers what it has begun and exits with 0.
- Tools, all in `nuni` (`nuni help`): `new`, `run`, `build`, `check --fix`, `test`, `bench`, `format`, `doc`, `explain`,
  `lsp` (see [editors](editors.md)) and `--watch`. A build without `--release` compiles in parts and keeps those that did
  not change: `programs/links` builds in 0.35 s after an edit, 4.4 s with `--release`.
- Packages from directories and git repositories: `nuni.toml`, `nuni.lock`, `add`, `remove`, `update`, `tree`
  (`nuni help`). `packages/token` is one, which `programs/links` uses.
- `programs/tally`, a server that counts a site's visits, with its page of statistics: 115,000 hits/s on 12 cores and
  50,000 on one, all written to SQLite, none lost when it is stopped at full load.
- [`Queue`](queue.md): what tasks hand to each other, with a limit.
- nuni and elmx are one since 2026-12-25; files are `.nuni`, projects have a `nuni.toml`.
- `programs/compiler`, the front end in nuni: lexer, parser, names, types, patterns and all their messages, the same as the
  Rust ones over the 1,501 test programs (but one with ports, which nuni has not) and all but about one in 300 of those
  damaged at random (`compare.py`). What it was like to write is in [friction](friction.md).
  On one core it takes 91 ms for its own source (130 before the last changes, Rust about 54).
- Next: `Task.compute`, a long computation beside a server's requests; an HTTP client, on streams.
- Open: TLS, PostgreSQL, large request bodies (hyper is faster), long computations starving other connections of their core.
