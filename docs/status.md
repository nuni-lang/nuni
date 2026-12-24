# Status

Optimizing generated code and the runtime (full pass, not finished).

- Against Rust, geometric mean of 18 programs: 0.93 (4.19 at the start, on 11 programs).
- Slower than Rust: Sort 2.5x, Points 1.8x, SortedWalk 1.7x, Scan 1.4x, Lines, Parse and Tree 1.2x, Arrays 1.1x.
- Level or faster: Append, Words, Lookup, Queens, Records, SmallLists, Strings, Fib, Lists, Binary (its trees are fused away, so it no longer measures allocation).
- Memory: about 6 MB at least, against 2 MB for Rust; up to 2.5x on programs that use more.
- `List` is the only sequence type, stored as blocks: see [Lists as blocks](list.md).
- Tests: run them with `--profile gate`, which keeps the checks between passes on. Last complete run: all pass.
- Now: Parse and Scan, then Sort. Kept and rejected changes: `perf-log.md`.
- Everything described here is committed, on `master`.
