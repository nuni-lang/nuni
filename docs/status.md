# Status

Optimizing generated code and the runtime (full pass, not finished).

- Against Rust, geometric mean of 16 programs: 0.88 (4.19 at the start, on 11 programs).
- Slower than Rust: Sort 5.3x, Points 2.5x, Words 2.2x, Lines 1.5x, Scan 1.5x, Parse 1.3x, Tree 1.2x, Arrays 1.1x.
- Level or faster: Binary (its trees are fused away, so it no longer measures allocation), Lists, Fib, Strings, Queens, Records, Append, Lookup.
- Memory: about 6 MB at least, against 2 MB for Rust; about 2x on most programs.
- Kept 13 changes, rejected 2: see `perf-log.md`.
- Now: pipelines that fuse in one form and not in another. Codex: Sort, Words, library producers and consumers, `runtime.c`.
- Waiting on the user: nothing is committed yet.
