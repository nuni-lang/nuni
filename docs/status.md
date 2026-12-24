# Status

The server half works: `main : Task String ()`, files, processes, TCP and HTTP, written in Elm on `runtime/src/host.c`.

- Tests: run them with `--profile gate`, which keeps the checks between passes on. Last complete run: all pass.
- Real programs: `bench/compiler` (a compiler in Elm, Rust and Go) takes about 1.6x Rust's time and memory, less of both
  than Go. The HTTP server answers about 126,000
  requests/s on one core in 5 MB and 750,000 on 12 in 29 MB, and uses every core it may.
- Small programs, `bench/run.py`: 0.93x Rust's time before the latest changes, which take about 9 % off.
- `List` is the only sequence type, stored as blocks: see [Lists as blocks](list.md).
- `Cell` shares state between requests: a counter 700,000 requests/s on 12 cores (Go 330,000, hyper 300,000), a
  dictionary of 10,000 with 5 % changes 790,000 (340,000, 306,000).
- Next: to be chosen. Handing work between cores only if measured to pay.
- Open: TLS, large request bodies (hyper is faster), long computations starving other connections of their core.
