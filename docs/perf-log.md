# Performance log

Goal: programs compiled by elmx as fast and small as C, Rust or Zig; never worse than Go.

## Environment and commands

- Ryzen 9 5900X, Linux, gcc 16.2.1 (`-O2`), rustc from `rust-toolchain.toml`. No clang, Go or Zig here.
- `python3 bench/run.py ELMX 5`: every program in `bench/programs` and its Rust counterpart in
  `bench/rust`; best and median of 5 runs, peak memory of one. Whatever differs by less than 5 % is noise.
- Correctness after each change: the whole suite (five-way differential tests: lowered Core, monomorphic
  Core, Low, binary, sanitized binary), debug builds checking every pass's result.

## Workloads

Fib (calls), Lists (map, filter, foldl), Tree (search tree inserts and folds), Records (a loop over a
record), Points (a list of records updated), Strings (building and joining), Binary (binary trees, all
allocation), Queens (search with lists), Parse (character by character), Append (`++`), Arrays (`Array`).

## Kept

Seconds, best of 5; "Rust" is the ratio to the counterpart.

| Change | Where | Evidence | Effect |
|---|---|---|---|
| Page allocator | `runtime/src/alloc.c` | malloc and free led every profile | Lists 1.753 → 0.949, Tree 1.085 → 0.567, Strings 0.338 → 0.159 |
| Lambda lifting and specialization of higher-order functions | `specialize.rs` | `elmx_apply` 23 % and captures 8.5 % of Lists | Lists 0.931 → 0.419, Queens 0.097 → 0.043, Points 0.159 → 0.127 |
| Inlining, known constructors, case of case | `simplify.rs` | enables the next; alone within noise | none alone |
| Drop specialization and reuse in place | `reuse.rs` | counts and frees of `map`'s cells, 40 % of Points | Points 0.123 → 0.024, Lists 0.449 → 0.214, Binary 0.145 → 0.084, Records 0.555 → 0.432 |
| Field reads moved to the arms that use them | `simplify.rs` (`sink`) | reads and counts before a `case` that needs none, in Tree | Tree 0.766 → 0.485 |
| Borrowed parameters, uncounted TRMC destinations, tag tests without reading the header | `perceus.rs`, `trmc.rs`, `lower.rs` | `dup`/`drop` pairs in folds and lookups; a heap cell per TRMC call | Points 0.027 → 0.021, Queens 0.033 → 0.022, Strings 0.126 → 0.114 |
| Fresh cells taken one by one; as many empty pages kept as lately used; lists freed in a loop | `alloc.c`, `rc.c` | `elmx_extend` 11 %, kernel page clearing 15 % and `elmx_release` 11 % of Lists | Lists 0.264 → 0.184, Parse 0.445 → 0.216, Strings 0.114 → 0.085 |
| Records, tuples and one-constructor unions of up to 8 parts held as their parts | `shape.rs`, `lower.rs` | store-forwarding stalls on the record in Records; two objects per element in Points | Records 0.437 → 0.127, Points 0.022 → 0.016 |
| Spare memory passed to callees that always allocate | `reuse.rs` | free and alloc 28 % of Tree, a pair per level of each insertion | Tree 0.447 → 0.165 |
| Fusion: a function that walks a list and the one that makes it become one loop | `fuse.rs`; `List.range`, `String.toList` written front to back | Lists spent its time on cells made to be read once | Lists 0.166 → 0.013, Parse 0.190 → 0.053 (137 → 15 MB), Binary 0.075 → 0.010 |
| Unions of up to 4 parts held as a tag and parts | `shape.rs`, `lower.rs` | a cell per `Just` or `Ok` crossing a call; no benchmark did, so Lookup was added | Lookup 0.039 → 0.031, others within noise |
| Functions that walk what they borrow have a copy that frees it on the way, used when the caller is its only holder | `perceus.rs` (`consuming`) | `elmx_release` 21 % of Sort and 18 % of Tree, a second walk | Sort 0.034 → 0.025, Tree 0.163 → 0.134, Points 0.016 → 0.014; a list held elsewhere 0.096 → 0.104 |
| Joins, array buffers, UTF-8 reads (Codex) | `runtime.c`, `String.elm`, `Array.elm`, `List.elm` | its own profiles | Append 0.021 → 0.009, Arrays 0.013 → 0.008, Fib 0.180 → 0.112, Parse 0.053 → 0.030, Strings 0.081 → 0.062 |

Geometric mean against Rust: 4.19 at the start, 3.31, 3.41, 2.24, 2.07, 1.93, 1.78, 1.54, 1.48; with fusion 0.90.
With Lines, Sort, Words and Lookup added: 1.04, 0.85, 0.88 (Sort made larger).

## Rejected

- **Aliases resolved while fusing, going down**: they hid the uses still to be counted, so pipelines were
  fused halfway and Lists got slower (0.228 → 0.346). They are resolved before a body is looked at.
- **Consuming copies used whenever the caller is done with a value**, whoever else holds it: a shared list
  took 46 % longer, every cell counted. Hence the test for a sole owner.

## Found on the way

- Function values holding other function values doubled their shape at each level: 118 nodes became 73,912.
  Shapes stop at 16 functions (`WIDTH`), and 1.98 MB of C became 0.11 MB.
- Empty pages kept for reuse did not count against `ELMX_MEMORY`: 89 MiB held under a limit of 64. They
  are given back before live data would pass it.
