# Performance log

Goal: programs compiled by nuni as fast and small as C, Rust or Zig; never worse than Go.

## Environment and commands

- Ryzen 9 5900X, Linux, gcc 16.2.1 (`-O2`), rustc from `rust-toolchain.toml`. No clang, Go or Zig here.
- `python3 bench/run.py NUNI 5`: every program in `bench/programs` and its Rust counterpart in
  `bench/rust`; best and median of 5 runs, peak memory of one. Whatever differs by less than 5 % is noise.
- Correctness after each change: the whole suite (five-way differential tests: lowered Core, monomorphic
  Core, Low, binary, sanitized binary), debug builds checking every pass's result.

## Workloads

Fib (calls), Lists (map, filter, foldl), Tree (search tree inserts and folds), Records (a loop over a
record), Points (a list of records updated), Strings (building and joining), Binary (binary trees, all
allocation), Queens (search with lists), Parse (character by character), Append (`++`), Arrays (growing, indexing and updating a list).

### Workload changes on 2026-12-24

Arrays keeps the same name, inputs and Rust implementation. The Elm version now grows a list
of two million integers with `List.push`, checks positions with `List.get`, overwrites every third
element with `List.set` and folds the result. Older entries measured the retired Array module.

Binary still builds 100 trees at depth 16. It now counts all nodes and then terminal nodes on the
same tree. The old single walk fused with construction. The new base case returns `Leaf` below
depth zero so the compiler also allocates the bottom level of nodes instead of sharing a constant.
Both languages now build 131,071 nodes per tree and print `19660700`. Earlier Binary timings and
geometric means below use the old workload and are not directly comparable.

SmallLists keeps 100,000 rows of 3 to 5 integers alive for two walks, summing lengths and then values.
SortedWalk sorts a permutation of 131,072 integers once, then makes 32 order-sensitive passes over it.
Its time includes construction and sorting.

Linked-cell baseline with `bench/run.py` pinned to CPU 8, best (median) seconds over five runs.
All outputs matched Rust.

| Workload | nuni | Rust |
|---|---:|---:|
| Binary, old single walk | 0.009 (0.010) | 0.437 (0.449) |
| Binary, two walks | 0.160 (0.171) | 0.462 (0.474) |
| SmallLists | 0.004 (0.004) | 0.004 (0.004) |
| SortedWalk | 0.019 (0.019) | 0.006 (0.006) |

## Kept

Seconds, best of 5; "Rust" is the ratio to the counterpart.

| Change | Where | Evidence | Effect |
|---|---|---|---|
| Page allocator | `runtime/src/alloc.c` | malloc and free led every profile | Lists 1.753 → 0.949, Tree 1.085 → 0.567, Strings 0.338 → 0.159 |
| Lambda lifting and specialization of higher-order functions | `specialize.rs` | `nuni_apply` 23 % and captures 8.5 % of Lists | Lists 0.931 → 0.419, Queens 0.097 → 0.043, Points 0.159 → 0.127 |
| Inlining, known constructors, case of case | `simplify.rs` | enables the next; alone within noise | none alone |
| Drop specialization and reuse in place | `reuse.rs` | counts and frees of `map`'s cells, 40 % of Points | Points 0.123 → 0.024, Lists 0.449 → 0.214, Binary 0.145 → 0.084, Records 0.555 → 0.432 |
| Field reads moved to the arms that use them | `simplify.rs` (`sink`) | reads and counts before a `case` that needs none, in Tree | Tree 0.766 → 0.485 |
| Borrowed parameters, uncounted TRMC destinations, tag tests without reading the header | `perceus.rs`, `trmc.rs`, `lower.rs` | `dup`/`drop` pairs in folds and lookups; a heap cell per TRMC call | Points 0.027 → 0.021, Queens 0.033 → 0.022, Strings 0.126 → 0.114 |
| Fresh cells taken one by one; as many empty pages kept as lately used; lists freed in a loop | `alloc.c`, `rc.c` | `nuni_extend` 11 %, kernel page clearing 15 % and `nuni_release` 11 % of Lists | Lists 0.264 → 0.184, Parse 0.445 → 0.216, Strings 0.114 → 0.085 |
| Records, tuples and one-constructor unions of up to 8 parts held as their parts | `shape.rs`, `lower.rs` | store-forwarding stalls on the record in Records; two objects per element in Points | Records 0.437 → 0.127, Points 0.022 → 0.016 |
| Spare memory passed to callees that always allocate | `reuse.rs` | free and alloc 28 % of Tree, a pair per level of each insertion | Tree 0.447 → 0.165 |
| Fusion: a function that walks a list and the one that makes it become one loop | `fuse.rs`; `List.range`, `String.toList` written front to back | Lists spent its time on cells made to be read once | Lists 0.166 → 0.013, Parse 0.190 → 0.053 (137 → 15 MB), Binary 0.075 → 0.010 |
| Unions of up to 4 parts held as a tag and parts | `shape.rs`, `lower.rs` | a cell per `Just` or `Ok` crossing a call; no benchmark did, so Lookup was added | Lookup 0.039 → 0.031, others within noise |
| Functions that walk what they borrow have a copy that frees it on the way, used when the caller is its only holder | `perceus.rs` (`consuming`) | `nuni_release` 21 % of Sort and 18 % of Tree, a second walk | Sort 0.034 → 0.025, Tree 0.163 → 0.134, Points 0.016 → 0.014; a list held elsewhere 0.096 → 0.104 |
| Joins, array buffers, UTF-8 reads (Codex) | `runtime.c`, `String.nuni`, `Array.nuni`, `List.nuni` | its own profiles | Append 0.021 → 0.009, Arrays 0.013 → 0.008, Fib 0.180 → 0.112, Parse 0.053 → 0.030, Strings 0.081 → 0.062 |
| Lists as blocks of elements, built front to back and written in place (`list.md`) | `list.c`, `builders.rs`, `refill.rs`, `whole.rs`, `lower.rs` | a cell and a cache miss per element in every walk | Points 0.0136 → 0.0094, SortedWalk 0.018 → 0.009, Strings 59 → 42 MB; Queens 0.017 → 0.019; mean of 17: 0.89 |
| `List.sortWith` on ranges by position (Codex) | `List.nuni` | a list per element | Sort 0.025 → 0.012 |
| Loops aligned to 32 bytes | `toolchain.rs` | the same code ran at 34 or 44 M cycles by where its loop landed | up to 30 %, Points |
| `String.repeat` and `String.join` in one buffer of the final size | `runtime.c`, `String.nuni` | 2,192 page faults in Parse against Rust's 373, from doubling and rounding up | Parse 0.032 → 0.028, Scan 0.035 → 0.032, both 15 → 9 MB; Lines 0.020 → 0.016 |
| `String.lines` finds and counts line ends eight bytes at a time | `runtime.c` | two byte loops, a third of Lines | Lines 0.0156 → 0.0132 |
| An object's fields read before a call given one of them (`early.rs`) | `early.rs` | `Dict.update` read the rest of a node after going down one side, so the node held that side and every update copied its path | Words 0.0131 → 0.0105; trees whose code reads first (`Dict.insert`, Tree) were in place already |
| Small pages for the first 512 KiB of the heap and the last 256 KiB of the stack, huge ones past them | `alloc.c`, `runtime.c` | 83 page faults and 6.3 MB for a program that adds ten numbers: the system backed the first byte of each by 2 MiB | 6.3 → 2.3 MB at least, about 4 MB less on most programs; starts in 1.0 ms, not 1.4; times unchanged. Small pages for the whole 2 MiB cost 450 faults, SmallLists 3.3 → 4.1 ms and Queens 21 → 23 |
| `List.sort` of numbers and characters by radix, runs found first; a hint that a list has more elements | `runtime.c`, `alloc.c` | comparisons were most of Sort | Sort 13.4 → 5.2, SortedWalk 8.8 → 6.4, Points 10.6 → 7.5 ms |
| Functions that tail-call each other in a circle are one C function, its calls jumps | `c.rs` (`circles`) | in the compiler benchmark, 98 MB of stack from its lexer: gcc makes no jump of a call that returns three words | 84 → 72 ms, 144 → 46 MB |
| A server's connections on every core, each core with its own heap | `cores.c` | one core of 24 at work | 256 connections: 126,000 → 757,000 requests/s on 12 cores; other programs as before |
| An integer's digits written directly, not by `snprintf` | `runtime.c` | 40 % of cycles of a JSON answer | JSON 49,000 → 69,000 requests/s on one core |
| A large body read straight into its string | `host.c`, `Http.nuni` | 17 reads for each 1 MB body | 1 MB echo 1,535 → 2,349 requests/s on one core |
| A large body collected in one buffer, and sent with its head by one `writev` | `host.c`, `Http.nuni` | 2 MB copied for each 1 MB echo | 64 KB copied; 1 MB echo on 12 cores 2,417 → 3,145 requests/s |
| Counts of several threads, tested for only when a count is not above 0 | `nuni.h` | a price for `Cell` | none on the 18 programs (0.99); the compiler 67.5 → 71 ms |
| A decimal read and written by our own code, not strtod and printf (Codex) | `double.c` | 3,000 ns to write one | reading 73 → 25 ns, writing 3,024 → 55 ns |
| Eight digits read and up to eight removed at a time | `double.c`, `json.c` | 52 % and 37 % of canada.json | decoding 9.3 → 6.7 ms, encoding 8.0 → 7.4 ms |
| A partial application that nobody else holds takes arguments in place | `runtime.c` | a copy for each field of a record decoded | small records 489 → 393 ns, with the above |
| The text written starts with room for 256 bytes; a name with its quotes and colon in one step | `json.c`, `Encode.nuni` | six copies of a growing text | small records 1,256 → 311 ns, with the above |
| The shortest decimal by one scaled interval, not a search (Codex) | `double.c` | 52 % of writing canada.json | 7.75 → 5.90 ms |
| Room in a text tested in place, punctuation pushed as a character, a float written into its place (Codex) | `runtime.c`, `json.c`, `Encode.nuni` | 12 % of writing a request in `nuni_str_reserve` | writing: request 402 → 328 ns, canada.json 5.90 → 5.12 ms |

Geometric mean against Rust: 4.19 at the start, 3.31, 3.41, 2.24, 2.07, 1.93, 1.78, 1.54, 1.48; with fusion 0.90.
With Lines, Sort, Words and Lookup added: 1.04, 0.85, 0.88 (Sort made larger).

### Type classes (2026-12-25)

The compiler before them against the one with them, 15 interleaved runs each: the 18 programs 0.992 times as long
(geometric mean), with code of the same size; `bench/compiler` 63.8 ms against 66.0, 48 MB both.

`Json.encode` and `Json.decodeString` against hand-written encoders and decoders, a list of 1,000 records of six fields
1,000 times, median of 5: writing 120 ms against 176, reading 226 ms against 379, 13.4 MB each. `programs/links` moved
from the second to the first: 184,600 lists/s against 179,100 with 64 connections, 61 MB both, within noise. Its binary
is 10 % larger, not from this but from `Task.andThen`, whose copies became larger when long chains were bounded.

### Streams (2026-12-25)

`bench/streams/run.py`, 210 MB of rows, medians of 5 in ms and the peak in MB; Rust and Go do the same work.

| | nuni | Rust | Go |
| --- | --- | --- | --- |
| Copy to `/dev/null` | 4.2 / 4.6 | 15.4 / 2.1 | 16.3 / 3.1 |
| Split lines, parse, filter, sum | 185 / 4.7 | 334 with iterators, 225 by hand / 2.2 | 444 / 12.0 |
| Characters of each line | 121 / 4.6 | 114 / 2.1 | 107 / 5.6 |
| 100 M numbers through four stages | 495 / 4.6 | 19, one loop | 68, one loop |

- Values travel in lists as large as what was read; a stage is one loop over each. Joining neighbouring stages by hand
  gained nothing: the time goes to the lists and strings, not to the steps between them.
- Bytes from a descriptor to another do not enter the program (Codex): a file of 210 MB over HTTP takes 40 ms and 5 MB.
- Lines are counted and cut 16 bytes at a time, into a list made at its size; a split whose fields are only looked at
  has its list on the stack and its fields as views (Codex): 502 to 187 ms for the same program.
- What gets a full buffer is read straight into its string; what gets little goes through a buffer that is already in
  the cache. Always reading straight cost requests of 20 KB 8 to 13 %.
- An echo of 100 bytes, one core: 117,000 requests/s against 127,000 before bodies were streams, 11 % more
  instructions. A stream that opens nothing runs without a scope, which took back half of the loss.
- A definition has at most 8 copies for functions that hold functions, and a loop 64 (`specialize.rs`): each use of a
  task was another copy of all it is made of. `tests/host/Bodies.nuni` went from 2.26 to 0.83 MB with `--release`; the 18
  programs take 0.99 of the time, and `bench/compiler` is the same program.
- `List.parallelMap`: each core marks what it makes and ignores the counts of all else, instead of putting the inputs'
  counts aside first: six passes over 200 files on 12 cores 214 → 116 ms. Only programs that use it have the test, which
  costs them 5 to 6 % on one core; the 18 programs take 1.00 of the time. See [parallel](parallel.md).
- A list in a record that is updated, `{ r | items = List.push x r.items }`, grows in place: fields are read before what
  changes them (`early.rs`), over calls that only look too, and an object with a field changed in place is owned
  (`perceus.rs`). 200,000 pushes into two lists of a record of nine fields: 20 s → 0.01 s. An update that leaves 8 words
  or more as they are does not write them (`c.rs`); for any number of words, Tree took 8 % longer. The lexer and the parser
  in nuni (`programs/compiler`, `parse 8` over 3.25 MB, 910,313 tokens): 833 → 53 ms on one core and 338 → 7.5 ms on 12.
  The Rust ones take 32.5 and 3.4 ms (`parse_speed`). The 18 programs take 1.00 of the time.
- A field looked at once a call has taken another field of its object is given a reference of its own (`perceus.rs`):
  `Done a state -> next a state` kept `Done`, and so a second reference to `state`, while `next` ran, and each `List.set`
  in it copied the list. 400,000 changes to such a state: 5.9 → 0.03 s. Names and types in nuni (`programs/compiler`,
  `check 15` over its own 32 modules and the library, 666 KB): 83 → 68 ms on one core and 57 → 43 ms on 12. The Rust
  phases (`check`, `NUNI_TIMINGS`) take 33 and 20 ms, with checks the other does not have yet, such as of patterns;
  peak memory 25 and 15 MB. Neither gains much from cores, as modules wait for those they import. 17 of the 18
  programs are the same machine code, and Words takes 1.00 of the time.
- **`do`**: the 18 programs are the same machine code as before it. The front end in nuni, with `do` in its names, takes
  the same time (66 ms on one core, 1,469 definitions, `check 20`).
- **All messages of the front end in nuni** (`check 20` over its own 48 modules and the library, 1,842 definitions, one core,
  best of 20, three runs): 107 → 118 ms and 5 % more instructions than when it only found types, for the checks of names,
  kinds, deriving, patterns and `main`. 81 ms on 12 cores. Rust takes 54 ms on one core (`taskset`, `NUNI_TIMINGS`; the
  tests are among its modules, and its build has the checks between passes). What a program without problems does not need,
  as types in full or which patterns are doubtful, is only found on a second time through a module that has some.
- **Functions that return functions** (`arity.rs`, before in `specialize.rs`): `State -> Step a` takes its state at once
  if all its uses give it, or if little is done before and the function returned would hold all it was given anyway.
  In the last case it must not hold more than before: a list it holds and someone changes in the meantime is copied.
- **What only looks at an object is done before the object is given away** (`early.rs`), also in other blocks, for every
  arm that gives something away, and for the length of a list held in it. A list walk moves to where it may not be
  needed only before something that would copy that list. 5.9 M list elements copied a round, now 0.13 M; a loop that adds
  to a list and asks for its length in one branch, 200,000 times: 11 → 0.005 s.
- **Taking a reference is always in place** (`nuni_dup`), one test for the usual case and the rest in a function: gcc had
  made it a call in programs this large. Going past an element of a list others hold leaves its count alone if the next
  one is in the same block. 7 % fewer instructions together.
- These, with two places changed in the program, on the front end in nuni (`check 20`, 1,842 definitions, one core, a
  browser running beside it):

  | | Before | After |
  |---|---|---|
  | Instructions | 26.8 G | 21.8 G |
  | Cycles | 11.5 G | 9.0 G |
  | L1 misses | 282 M | 151 M |
  | Time a round, best of 4 | 130 ms | 100 ms |

  The 18 programs: 5 are the same machine code, the others 1.004 times the cycles in the mean (best `Tree` 0.95; worst
  `Lines` 1.06, `Words` 1.04, `Queens` 1.03) and 1.009 times the instructions (`Lookup` 1.11).
- **References nothing needs are left out** (`settle.rs`, a last pass over counted Low): a `dup` and a `drop` of a variable
  what it was read from keeps alive, and a `dup` before a choice goes to the arms that need it. `state.slots` had been
  given a reference for each look at one element. A closure no one else holds gives what it holds away uncounted
  (`nuni_take_captures`). The front end in nuni: 21.5 G → 19.4 G instructions, 8.4 G → 7.9 G cycles; Tree 5 %.
- **`nuni_release`** (13 to 17 % of the front end in nuni) goes through a list with its place in registers and frees an
  element nothing of which dies with it without the dead stack: 2 to 3 % of the front end, 3 % of Binary.
- **gcc's `max-inline-insns-single=200`, `inline-min-speedup=15`**: with `nuni_dup` always in place, `nuni_str_new` had become
  a call in Lines (8 % slower). Lines is now 0.96 of its time before that, Binary 0.91, the front end the same.
- All of these on the front end in nuni: 26.8 G → 19.5 G instructions, 11.5 G → 8.3 G cycles since before `arity.rs`. The
  18 programs: 0.99 times the cycles in the mean; Queens 1.02 to 1.05, from how gcc lays registers out (2 % more
  instructions).
- **Code in its natural order copies no list** (`simplify.rs`, `look.rs`, `settle.rs`): updates of one record one after
  another are one update; a list is read before the call that is given the rest; and a count is moved down to the path
  that needs it. 40,000 turns of a chain of updates: 633 M → 3.5 M instructions; `tests/run/NaturalOrder` at 2 M turns:
  10.7 → 0.09 s. A pairing heap written plainly 3.70 G → 1.82 G, the version tuned by hand 1.92 G.
- **`List.set` in its caller**, where the width of an element is known: Arrays 0.87 times the instructions together with
  the last, Words 0.92; 18 programs 0.99.
- **A Float in an integer's word** in a union that would otherwise be an object, and **an object made in the branch that
  needs it**. The interpreter like Lua, in G instructions, before all of these and now: fib 10.05 → 6.77, sieve
  9.88 → 5.91, tables 9.41 → 6.15, closures 5.32 → 3.62. The 18 programs do not change.
- **An element taken out of its list while it is changed** (`hollow.rs`), and **no question asked twice** (`same.rs`):
  `List.set i (f x) xs`, where `x` was read of `xs` at `i`, held `x` twice, so `f` copied it. The list gets a hole in its
  place until it has the new one. A cell set in a grid of 100 lists of 1,000: 1,352 → 97 instructions, 154 → 7 ms for a
  million. The 18 programs do not change.
- **The same where the simplifier has moved the read into the call** (`hollow.rs`), and where what is given the element
  changes only a part of it (`look.rs`): `Branch (List.set i (add key (List.get i parts)) parts)`, with `add` a function
  that takes its argument apart, copied a part at each level. Counting 100,000 integer keys in a tree of tables like
  that: 281 → 39 ns a key. The 18 programs do not change.
- **A hole only in the arms that fill it** (`hollow.rs`): where another arm gave the list away, as an insertion that splits
  a full node does, no arm got one. Counting in a B-tree: 1,000 integer keys 131 → 60 ns a key, 100,000 383 → 162.
- **A `Dict` found by hashes, in no order** (`Dict.nuni`; `mono.rs` makes the hash of a type of keys). Up to 8 entries are
  a list looked through, up to 256 a list with an index of slots, and more are in 16 parts by their hashes. Unlike the
  version under *Rejected* it never sorts, has one list for keys and values, and hashes tuples, records, unions and
  `Float`s too. M cycles: log analyzer 6,620 → 4,689 (52 → 43 MB), grid 256 → 161, front end checking itself 404 → 407,
  `bench/compiler` 255 → 250, docs site 36 → 36, Lua's tables 1,709 → 1,758 and 170 → 177; Lookup 0.63, Words 0.83,
  Tree 1.00. ns a key, counted / looked up: 1,000 integers 63 → 17 / 29 → 10, 100,000 181 → 58 / 109 → 27, 1,000,000
  497 → 151 / 388 → 77; strings 94 → 23 / 58 → 14, 346 → 118 / 250 → 52, 673 → 196 / 598 → 107. Slower: changing a large
  one with string keys while the old one is held, 516 → 786 at 100,000 and 1,115 → 2,027 at 1,000,000.
  Parts of 512 made that 1,426 and of 128 488, with the rest slightly better and worse. A table with a key 128 slots
  from its own becomes a tree: 200,000 integers chosen to collide took over 15 s without that, and 0.09 s with it.

**Changes moved to the branch that needs them; `Dict.update` reads once** (`simplify.rs`, `hollow.rs`), 2026-12-27. A list or text that was added to in a
`let` before a branch was held by both sides, so each step copied it. The change now stands in the branch that uses it. `Dict.update` took the
entry out while the table still held it. A loop that pushes before a branch 380 → 10 ms; `Dict.groupBy` of 400,000 elements 26 s → 6 ms. The 18
programs and `bench/compiler` (60 ms) are as before, but Lists, 7 → 9 ms: the same instructions, of which one loop now lies across two lines of the cache.

## Rejected

- **A `Dict` as a B-tree**: up to 16 entries a node, side by side in a list, integer and string keys
  found and entries shifted by C. Faster at 1,000,000 integers (counted 549 → 265 ns, looked up 363 → 209) and in
  order (100 keys 86 → 67), about as fast for 1,000 keys. But a node is two objects, and the search does more than the
  tree's steps down nodes that are in the cache. M cycles: front end checking itself 401 → 425, `bench/compiler`
  240 → 260, Lua's tables 1,712 → 1,790, grid 257 → 309, log analyzer 6,180 → 6,225, Lookup 1.9 to 2.0, Tree 2.1 to 2.2,
  Words 0.98. Nodes of 8 were slower and of 32 about the same (Lookup 1.87, Tree 1.99).
- **A `Dict` found by hashes** for `Int`, `Char` and `String` keys: up to 32 keys in order, more in
  hash tables under 16-way nodes, sorted by a radix sort when read in order. Large ones gain much, ns a key, tree and
  hash: 100,000 integers counted 185 and 48, looked up 105 and 24; strings 282 and 126, 208 and 72. But making four keys
  costs 57 and 119, and reading 100 in order 86 and 1,430. Programs do more of the second, M cycles: log analyzer
  6,076 → 4,756, Lookup 0.68; self-hosted front end checking itself 409 → 417, type inference (`bench/compiler`)
  245 → 251, Lua's tables 1,711 → 1,831, a grid search with tuple keys (still the tree) 254 → 283, Tree 1.36,
  Words 1.13.
- **Aliases resolved while fusing, going down**: they hid the uses still to be counted, so pipelines were
  fused halfway and Lists got slower (0.228 → 0.346). They are resolved before a body is looked at.
- **Consuming copies used whenever the caller is done with a value**, whoever else holds it: a shared list
  took 46 % longer, every cell counted. Hence the test for a sole owner.
- **A string's bytes and length found once, before a loop over its characters** (Scan, Parse), by hand in the C: 13 %
  fewer instructions, yet 146 → 166 and 121 → 125 M cycles; with every label aligned 134 and 107, but aligning them
  everywhere costs the 18 programs 3 % on average (Lists 29 %). Leaving out the second bounds check as well helps one
  and hurts the other. How gcc lays the loop out decides it, not the work done.
- **Other flags**, cycles of 18 programs: `-fno-tree-pre` 1.00, `-march=native` 0.99, `-O3` 0.93 but only as it runs
  Parse's five equal turns once; 1.00 without it, and Lists and Lookup 30 % slower.

- **The head and a large body of an answer sent in two writes**: 0.7 to 2 % faster, within noise.
- **`Infer` of the front end as a type of its own, written with `do`**: 67 to 70 → 72 to 74 ms on one core (1,495
  definitions, best of 20, three runs), 11 % more instructions. A step is then a function that has to be made; see
  [do](do.md).

- **Sums of up to six parts held without an object** (four now): 3.5 % more instructions in the front end in nuni.
- **No reference of its own for a list an element is looked up in by index**, in `perceus.rs`: the object the list is in was
  then kept for it, and its other lists copied at each turn (`tests/run/OnceTaken`: linear to quadratic). `settle.rs` gives
  the same without that.
- **A function that returns a function taking all arguments wherever its result is called at most once**: needs to know
  that, that the work before has no effect and ends, and that nothing it would hold longer is changed in the meantime. The
  first versions gave 20.6 G instructions in the front end in nuni and were wrong in ways the suite did not see (effects
  swapped, a program that never ends ending, lists copied); right, it gave 21.77 G against 21.82 without, for 470 lines.
- **A length asked for where several paths meet found at the end of each path instead**, so that the list can be given
  away: no fewer copies in any program at hand, for 130 lines.

## Hashes

GB/s of `runtime/src/crypto.c` and of OpenSSL 4.1's assembly, on the Ryzen 9 5900X, 1 MB at a time (1,000 bytes in brackets), best of 5:

| | plain C | with the processor's instructions | OpenSSL |
|---|---|---|---|
| SHA-1 | 0.27 | 2.46 (2.42) | 2.48 (1.96) |
| SHA-256 | - | 2.32 (2.27) | 2.28 (1.87) |
| SHA-512 | 0.52 (Monocypher's) | 1.02 (0.90) | 1.10 (0.94) |

For SHA-512, AVX2 prepares the words and the rounds stay ordinary C. What made it fast is a barrier after the words are stored:
without it gcc takes them back out of the wide registers. Slower were the words of two blocks at once, as OpenSSL does it
(0.83), rounds in inline assembly (0.86), and all of it in a short loop (0.55).

## TLS

A program in nuni and one in C with blocking sockets, against the same server on the same machine, best of 6, in ms (Ryzen 9 5900X, OpenSSL 4.1.1):

| | nuni | C |
|---|---|---|
| receive 2 GB | 888 | 952 |
| send 2 GB | 1319 | 1198 |
| 50,000 lines there and back | 1374 | 1180 |
| 1,000 connections | 992 | 1005 |

A line there and back takes 4 us more, as a fiber waits with epoll and then reads. Larger buffers for reading, or keeping
them while a connection is idle, were no faster.

## Compressing

MB/s for 30 MB of source code, unpacked size, best of 2, on the Ryzen 9 5900X. The streams of the program in nuni also read and write files:

| | pack, nuni | pack, C | unpack, nuni | unpack, C |
|---|---|---|---|---|
| gzip whole (libdeflate) | 107 | 110 | 1257 | 1360 |
| gzip stream (zlib-ng) | 84 | 85 | 1021 | 1049 |
| zstd stream | 237 | 278 | 1449 | 1350 |

The 32.8 million lines of a gzip file of 1.2 GB unpacked counted by `Stream.lines`: 2.15 s in 12 MB of memory; `zcat | wc -l` takes
3.42 s. Plain zlib, which most programs link, unpacks at 454.

## HTTP client

Against nuni's server on four other cores, `Client.fetchText` and Go 1.27's `http.Client`, both built with `--release`, median of three; processor time in brackets:

| | nuni | Go |
|---|---|---|
| 40,000 requests, one after the other | 1.03 s (0.58) | 1.87 s (1.70) |
| 320,000 over 64 connections | 3.49 s (2.72) | 2.77 s (7.83) |
| 1 GB, read and dropped | 0.29 s (0.12) | 0.39 s (0.23) |

curl gets the 1 GB in 0.28 to 0.31 s. A request takes 8.5 µs of a core, most of it the system's, and Go's 24. Go is sooner done over 64 connections as it
uses all four cores it has: tasks of one nuni program run on one core, except the handlers of a server.

## Looking for bytes

Counting `<`, `>`, `&` and `"` in 100 MB, ms: a loop over `Bytes.get`, the same in C, and in C a call for each that looks at 16 bytes at once:

| one of them every | nuni | C | C, 16 at once |
|---|---|---|---|
| 3 bytes | 67 | 55 | 97 |
| 10 bytes | 66 | 55 | 37 |
| 30 bytes | 65 | 55 | 14 |
| 100 bytes | 71 | 56 | 7 |

`Bytes.indexOfAny` and `indexOfNone`, called for each: 150, 82, 36 and 20 ms, the same with a set of 64 letters and digits, and 13 ms with
1,000 bytes between two. They compare 16 bytes at once with the set's ranges, in C that gcc makes SSE2 or NEON of. A call takes some 6 ns, so for
what comes every few bytes the loop is better. Written out for each number of ranges they were no faster.

Without `--release` the loop takes 700: additions are calls there. Measure with it.

## Archives

Seconds, on the Ryzen 9 5900X, files in memory (tmpfs). The programs in nuni also make a SHA-1 of what they unpack:

| | nuni | others |
|---|---|---|
| tar of 70,000 small files | 0.93 | GNU tar 0.38 |
| ZIP of them | 1.33 | 7-Zip, fastest level 1.44; Python 2.49 |
| all files of that ZIP | 0.35 | |
| ZIP of 49 MB of source code | 0.61 | 7-Zip, normal level 4.03, 5% larger |
| the same back | 0.07 | unzip 0.20 |
| 5 GB of zeros back, in 12 MB of memory | 2.50 | unzip 16.55 |

Opening a file and asking for its size went to a thread of the pool, which took most of the time for small files (2.24 s for the tar). Now that
is done at once if the path is in the system's memory (`openat2` with `RESOLVE_CACHED`), as then it waits for no disk. A ZIP is read
from one descriptor by position, where each of its files was opened twice before (3.10 s).

## Calculations on another core

`Task.compute` (`--release`, Ryzen 5900X), in ms; [parallel](parallel.md) has the server.

| | There | Here |
| --- | --- | --- |
| Sum up a tree of a million nodes made here | 3.7 | 3.3 |
| Make one | 14.4 | 7.2 |
| 8 times `fib 38` | 70 | 334 |
| Ask for a number, for each of 100,000 | 0.012 | |

1,000 results of 2.6 MB each, one after another: 370 page faults in all, so their memory is used again. A program without
`Task.compute` has none of its code.

## Found on the way

- Function values holding other function values doubled their shape at each level: 118 nodes became 73,912.
  Shapes stop at 16 functions (`WIDTH`), and 1.98 MB of C became 0.11 MB.
- The suite built with `--release` skips the checks between passes. `--profile gate` has them, and is what to
  run: the debug compiler rejected valid programs for a rule of the checker that was too narrow, unseen.
- Empty pages kept for reuse did not count against `NUNI_MEMORY`: 89 MiB held under a limit of 64. They
  are given back before live data would pass it.
- gcc 16.2 with `-O2` passed 0 where one of four calls passes 65,536 (`tests/host/Files.nuni`): its value ranges
  across functions are wrong there. `-fno-ipa-vrp` turns them off; the 18 programs run as fast without.
- `Task.andThen` with its small helper written out in it made 10 MB of C from `tests/host/Cells.nuni` instead of 2.4, and
  the build with sanitizers ran into its time limit.
- `.out` files hold what goes to stdout, and `Debug.log` writes to stderr: an optimization that swapped two effects passed the
  whole suite. Two reviews found it and 14 more faults; `backend.rs` now looks at both, and `tests/run/Once*`,
  `StepsInPlace` and `functions_worked_out` are what they found. One was older: `make 3 (f x)`, `make` with one parameter,
  did what `make` does before `f x`.
- An access log of a million lines (117 MB), read as a stream and counted in dictionaries: 2.35 s, Go 1.29 s, the first
  program found slower than Go's. About 38 % of the cycles go to `Dict` and `Set` with 256,000 strings as keys, whose
  trees have a node for each entry and look at its neighbour at each level. Next: `Dict` as a B-tree.

## Udp

Packets of 100 bytes sent back, server and client each on a core, against `recvfrom` and `sendto` in C (no loss in either):

| on their way | nuni | C |
| --- | --- | --- |
| 1 | 54,000/s | 65,000/s |
| 64 | 209,000–224,000/s | 207,000/s |

With one at a time, nuni waits in epoll, where the C program waits in `recvfrom` itself. 5 MB of memory at most.

## Pages

The package `nuni/html`, a table of 10 rows (2.7 KB) and one of 1,000 (262 KB), 52 to 55 MB in all, on one core. Go 1.27 makes the
same bytes:

| | 10 rows | 1,000 rows |
| --- | --- | --- |
| `nuni/html` | 238 ms | 218 ms |
| Go, `html/template` | 1,280 ms | 1,190 ms |
| Go, strings written by hand | 98 ms | 102 ms |

An element is a value of a type, written at the end when all are there. As functions that write at the end of one buffer they took 250 ms where
values took 210 (both before the byte searches), and as strings put together, which `tally` did, 370. `Bytes.indexOfAny` for escaping took the
values to 190. Of the time now, about a third goes to adding short texts such as `<` and `td` to the buffer one by one, and about a tenth to freeing
the elements. `tally`'s page of statistics takes 0.12 ms, before 0.14.

## Reading HTML

`Html.Parser.page` against Go's `golang.org/x/net/html` 0.44, the best of 20, both without freeing the tree in Go's time:

| | nodes | nuni | Go |
| --- | --- | --- | --- |
| An article of Wikipedia, 806 KB | 15,477 | 8.0 ms | 7.0 ms |
| The chapter on this in the standard, 884 KB | 35,013 | 11.0 ms | 9.6–10.3 ms |

Text made to be slow, such as 20,000 times `<table><b>x`, took 16 s at first and now a few ms. The reason was `let otherwise = …`: a `let` runs at once in
nuni, so each token did the work of all branches, and as those held the tree, each change copied it. As functions, `otherwise ()`, they cost nothing.
Children are inserted from the end of the list, and one that is moved leaves a gap, as `List.filter` was the next to grow with the square.

`Bytes.indexOfAny` remembers 8 sets now, not 4: the parser has seven, and making them took 3%.

## CSV and TOML

| | nuni | Go |
| --- | --- | --- |
| CSV, 54 MB, 1.5 million rows as cells | 254 ms | 208–223 ms (`encoding/csv`) |
| the same as records, by name; in Go by position, by hand | 400 ms | 272 ms |
| TOML, a lock file of 2.6 MB | 11.8 ms | 10.8 ms (`go-toml/v2`), 73 ms (`BurntSushi/toml`) |
| TOML, 20,000 small tables, 1.7 MB | 64 ms | 1,283 ms, 182 ms |

Reading the CSV takes 12 MB of memory.

**An element given on in something new.** `List.update i (\node -> f (Just node)) xs` copied what is in the element, as the pass that takes it out of the list (`hollow.rs`)
saw a change only in `f node`. It now looks into constructors and records that are given to a function: the lock file took 322 ms before.

`Bytes.indexOfAny` also remembers sets of 65 to 128 bytes: TOML's names and numbers have 67, and making that set took 37%.

## XML

| | nuni | others |
| --- | --- | --- |
| a feed of 27 MB as a tree | 190 ms | 509 ms (Go), 470 ms (Python's `ElementTree`, in C) |
| each of its items, from a stream | 179 ms | |

**A field changed after a choice.** `{ state | open = case state.next of … f state.open }` held `open` twice while the new one was made, so each change of a list in it
copied the list: a document with many elements took quadratic time, 16.3 s where it now takes 0.19 s. `hollow.rs` took a field out only where nothing is decided
on the way. It now reads all fields first there and makes the record anew. The self-hosted front end checks itself as fast as before (64 to 65 ms, 65 to 67 without).

## Markdown

Read and written as HTML, best of 8 and more:

| | nuni | `cmark` (C) | `goldmark` (Go) |
| --- | --- | --- | --- |
| these documents, 203 KB | 2.2 ms | 1.4 ms | 3.7 ms |
| CommonMark's own text, 205 KB | 2.6 ms | 1.7 ms | 2.7 ms |

Reading takes 1.3 and 1.6 ms of it. Of 60 hostile texts of 50 KB to 1 MB none takes longer than 106 ms.

## YAML

4.3 MB, 12,000 services with lists, mappings in brackets, quotes and folded texts, as a value of any shape: 81 to 93 ms. Go takes 627 ms (`yaml.v3`) and 653 ms
(`goccy/go-yaml`). Writing it takes 40 ms. Of 45 hostile texts none takes longer than 27 ms.

## Connections that several cores use

Each core that had waited for a connection once was woken by everything that came on it later. With 10 cores and 10 connections to PostgreSQL 86 % of the events
were for nobody there. Now epoll is asked for one event at a time, from the moment a second core waits for a connection: 72,400 → 83,500 requests/s with 10 cores,
56,100 → 70,500 with 4, and 67 → 50 and 47 → 37 µs of processor time for each. One core and servers without such connections are as before (719,000 and
716,000 requests/s). See [postgres](postgres.md).

## One order of all `Float`s (2026-12-27)

NaN is now equal to itself and after every number, for `==`, `<`, `compare`, sorting and keys. Seconds, best of 9, one core,
release builds of before and after (`-0` and NaN never occur in them):

| Program | Before | After |
|---|---:|---:|
| Mandelbrot, 2 million points, up to 200 steps | 0.561 | 0.561 |
| largest of a million, 200 times | 0.263 | 0.221 |
| `List.sort` of a million, 10 times | 0.311 | 0.317 |
| a `Dict` of a million keys | 0.132 | 0.132 |
| `List.filter (\x -> x < n)` of a million, 200 times | 0.149 | 0.111 |

Written plainly it cost 5 % in Mandelbrot and 14 to 40 % in sorting, whichever way gcc laid out the branches. A comparison with a number that is
known is one test again (`nuni_float_before`), and a list is sorted by the bits of its `Float`s as one of `Int`s is (`nuni_sort_key`).

## Lines end alike, and `False` is 0 (2026-12-27)

`String.lines` takes only `\n` and `\r\n` for an end now, and has none after the last one. The program and Rust's (`str::lines`) print the same. It first took
0.017 s instead of 0.012: a call of `memchr` for each line costs more than looking at its first 64 bytes, and `nuni_str_new` was no longer inlined. Now it is
0.012 again. `String.words` gave no word for an empty text through an `if` around the function that makes the list; that hid it from the fold that takes it apart,
and 16 MB were needed instead of 3. The test is in the recursive function now.

`False` is 0 and `True` is 1 in the C, where it was the other way round, `Nothing` comes before `Just`, and `List.set` outside of the list stops the program. Of the 18
programs, Lists went from 0.012 to 0.008 s, and the others are as before, within the noise.

`List.unique` of a million, 300,007 of them different, sorts twice: 0.050 s for `Int`, 0.34 s for `String`. Through a `Set` those are 0.055 s and 0.079 s.
`Dict` is made of lists, so `List` cannot use it; a table of hashes of its own would be the way.

## The compiler, and whether two texts are equal (2026-12-29)

`==` and `case` on texts asked `nuni_str_compare` which of the two is before the other, and then whether that is neither. Now they ask `nuni_str_eq`, which looks at the
lengths first. A `case` with nine words, for 38 million words: 0.63 s before, 0.39 s now (median of 5, release).

The compiler on its own source, 44,500 lines (release, one after the other in turns):

| | Before | After |
|---|---:|---:|
| writing its C | 7.97 | 7.48 |
| `check` | 1.26 | 1.20 |

The first is from asking once for all which functions a body needs, the second from opening the type of an imported name where it is used, and not those of all modules
before each module (3 %), and from the texts (1 %). A one-line program did not get measurably faster: about 0.07 s, most of it the library, which is read and checked each time.

Skipping functions that nothing changed in, in the later rounds of `Term.Simplify` and `Term.Fuse`, saved nothing measurable and made the C of 6 of 161 programs worse, so it
was left out.

## An element by its place is a part of its list (2026-12-29)

The first element of a list that a function is lent was a part of that list, and nobody counted for it. One that was looked up by its place was a value of its own. So
`Dict.getHashed`, which goes down a tree of lists by places, could not be lent its `Dict`, and each lookup in a large one counted. Now such an element is lent on with its list. If the
function holds the list itself, the element is still counted at once: the list may be changed next, and must not be held for longer.

Of 161 programs 26 have other C, none with more counting. `Lookup`, 8 runs: 106.7 million cycles before, 93.6 now (alpha.3: 88.8). The compiler on itself: `check` 1.21 s
before and 1.18 now, writing its C 7.44 s and 7.34 (5 runs each).

Of the 18 programs only `Parse` is still clearly slower than with alpha.3 (1.18 times). Its loop is the same but for the order in which gcc puts the blocks.

## How many turns the optimizer takes (2026-12-29)

`Term.Optimize` makes copies, looks at how many arguments are given at once, and simplifies, three times. That was a guess. The compiler on its own source, release builds,
each made with that number of turns:

| Turns | `check` | writing its C | size of its C |
|---|---:|---:|---:|
| 2 | 1.68 s | 6.9 s | 35.0 MB |
| 3 | 1.17 s | 7.0 s | 39.0 MB |
| 4 | 1.15 s | 8.0 s | 47.1 MB |

So it stays at three. The small programs do not show it: with two turns only 3 of 161 count or call differently. A change of the optimizer has to be measured with the compiler
itself as well. With one turn `Words` and `Tree` already call functions they do not know.

## A new entry in the memory of the old table (2026-12-29)

`Dict.insert` takes a table apart, finds the free slot, and called a function that makes the new table. The memory of the old one was freed before that call, and asked for
again in it. Now the usual case, in which there is room, is written where the table is taken apart, and only the others are a call. `Dict.update` is the same.

Cycles, median of 15 runs: `Tree` −8 %, a million times `Dict.update` −6 %. The compiler on itself: `check` −0.2 %, writing its C −0.7 %.

## A list that is known to be ours (2026-12-29)

`List.push` asks whether somebody else has the list and whether it is one block. In a loop that hands its list on, the answer is known after the first time. `Term.Grow` makes
a second function for the rounds after that, which only asks whether there is room. In a build with checks, the runtime looks each time whether that is true.

`Arrays`: 27 % fewer cycles, 24 % fewer instructions. The compiler on itself: `check` −1.5 % cycles, writing its C −0.2 %, and 1 % more C. 268 of its 1,301 places that add to
a list are of the new kind. Of 161 small programs 9 have other C.

Three other ways were measured first:

- A list that is being built from its front, as `Term.Build` has, saves as much. But a list that comes from outside had to be copied at the start, also where nothing is added.
- One short path in `nuni_list_push`, and all that is unusual in a function of its own, for every `push` of every program: `Arrays` 16 % more cycles, `Tree` and
  `Dict.update` 2 to 3 % more. Left out.
- A list that is known to be ours for `List.set` too, tried by hand: 10 % fewer instructions and 3 % more cycles. Left out.

## What the assembly shows, tried by hand (2026-12-29)

The C of six programs was changed by hand after reading what gcc makes of it (with Astra), to see what is worth a rule in the compiler. Change of the median of 15 runs:

| Program | What | Instructions | Cycles |
|---|---|---:|---:|
| `Strings` | count the pieces of a text without making them | −46.5 % | −48.2 % |
| `Arrays` | a list built in one block | −30.2 % | −27.2 % |
| `Arrays` | fold a block at a time | −5.6 % | −13.1 % |
| `Parse` | one step to the next character, before the branches | −3.1 % | −14.0 % |
| `Parse` | an address in the text for its position | −20.6 % | −10.8 % |
| `Points` | four elements for each question about the end | −42.3 % | −12.5 % |
| `Points` | the end looked up once | 0 % | +41.2 % |
| `Scan` | an address in the text for its position | −20.8 % | −7.1 % |
| `Tree` | the new entry in the memory of the old table | −10.9 % | −9.5 % |
| `Tree` | a hole that takes the child out | −4.6 % | −2.3 % |

The second row and the one about the table are built, as above. The others are not.

## What each branch computes, once before them (2026-12-29)

A loop through a text goes on with the place of the next character in each branch of its `case`, and how many bytes the last one had was asked in each. `Term.Common` computes
before the branches what all of them compute, if it is a number made of numbers and has a function of the runtime in it. It is never more work than before.

`Parse`: 14 % fewer cycles, 3 % fewer instructions, as when it was tried by hand. Of 161 small programs 5 have other C. The compiler on itself: `check` +0.4 % cycles, writing
its C +0.9 %.

## Values that are functions, and the packages beside Rust (2026-12-29)

`indexOfAny = indexOfSet 0` is a value that holds a function with one argument. Each use went through that value, with the arguments packed. `Term.Simplify` now sees what a value of
the program is made of, so an application of it is an ordinary call, and `settings.port` of a record that is written there is known. The value is still made once where it is given on.
The compiler on itself: `check` +0.1 % cycles, writing its C −1.0 %.

In the runtime, `nuni_utf8_valid` looks at the last bytes of a text in one go, and short sets of bytes are compared without a call. In `markdown`, ordinary ends of lines stay in the
text around them, and the first byte of a line decides what can begin there (with Codex).

The best of three rounds in ms, on one core, all changes together. Rust is as measured this morning, with the newest releases:

| | Before | After | Rust |
|---|---:|---:|---|
| CSV, cells | 115.0 | 88.8 | 54 (`csv`, which keeps no text for each cell; 131 if it does) |
| CSV, records | 210.7 | 164.7 | 77 (the same; 132 if they are collected) |
| HTML, Wikipedia | 7.57 | 6.64 | 7.6 (`html5ever`) |
| HTML, the standard | 15.0 | 13.3 | 11.9 |
| Markdown | 2.94 | 2.37 | 0.8 (`pulldown-cmark`), 1.8 (`comrak`) |
| TOML | 19.5 | 17.4 | 29 (`toml`) |
| XML | 132.5 | 118.6 | 65 (`roxmltree`) |
| YAML | 63.1 | 57.8 | 85 (`serde_yaml`) |

## Large objects that come and go (2026-12-29)

`redis` beside the client of Rust (`redis` 1.8, 4 cores for the client, 2 for the server), commands in a second and ms:

| | nuni | Rust |
|---|---:|---:|
| `get`, one after the other | 18,100 | 23,200 |
| `get` by 50 tasks | 295,000 | 487,000 |
| `get` by 500 tasks | 488,000 | 860,000 |
| a list of 100,000 texts | 12 | 16.5 |
| a text of 1 MB, 100 times | 116, now 39 | 27 to 46 |

The tasks of nuni are on one core here, and those of Rust on four. With one core for each, in two runs:

| | nuni | Rust |
|---|---:|---:|
| `get`, one after the other | 20,500 to 20,800 | 23,900 to 24,000 |
| `get` by 50 tasks | 300,000 to 301,000 | 508,000 to 520,000 |
| `get` by 500 tasks | 453,000 to 502,000 | 496,000 to 523,000 |
| a list of 100,000 texts, ms | 11 | 14.9 |
| a text of 1 MB, 100 times, ms | 36 to 38 | 23 to 25 |

In the last row of the first table nearly all of the time went to the system: the C library gave each megabyte back when it was free,
and the next one had its pages cleared again. The runtime now has it keep up to 8 MB (`nuni_keep_large`). The parsers take the same time as before, and 14 MB less to 5 MB more memory.

## A second step of GCC that is wrong (2026-12-29)

With `-O2`, GCC 16.2.1 took a parameter for 0 in all calls when it is 0 in one and the others come from `if (from < 0) from = 0;`. `Bytes.slice 1 2` of two bytes gave both, without a word. It is its
knowledge of bits across functions; `-fno-ipa-bit-cp` turns that off (`Command.Cc`, `runtime/tests/across.c`). Of 900 small random C programs 327 were wrong before and none after. Other versions of GCC were not
tried. It costs CSV 5 to 6 %, HTML 4 % and XML 2 %; TOML, YAML and Markdown take the same time within 1.5 %. All releases up to alpha.4 have the mistake in what they build with `--release`.

## Bytes joined at once, and HTML (2026-12-29)

`++` of `Bytes` is now the primitive one, as that of `String`, so several in a row are one step (`Host.nuni`). A search for one byte is `memchr`, and names of sets of 4 to 8 bytes are compared
as two words. With what changed in `html` (the current element is looked up once for each token, and what is written goes straight to the end of the page), in ms, best of 3 rounds:

| | Before | Library | And `html` |
|---|---:|---:|---:|
| Read wiki.html | 6.76 | 6.50 | 6.22 |
| Read parsing.html | 13.42 | 13.07 | 12.35 |
| Write parsing.html | 3.69 | | 2.74 |
| Markdown to HTML | 2.41 | 2.24 | 2.23 |

CSV, XML, TOML and YAML differ by less than 5 %, which is hardly more than between two runs.

## A cell on one core (2026-12-29)

What a `Cell` held was always copied to memory of all threads, with locks and atomic counts, though most programs run on one core. Now it keeps the value as it is until a second thread runs code of the
program: the first core of a server, `Task.compute` or `List.parallelMap`. Just before, the values of all cells there are get copied (`nuni_cells_share`). `redis`, one core, commands in a second:

| | Before | Now | Rust |
|---|---:|---:|---:|
| `get`, one after the other | 20,600 | 21,100 | 23,600 |
| `get` by 50 tasks | 301,000 | 370,000 | 511,000 |
| `get` by 500 tasks | 453,000 to 502,000 | 662,000 | 524,000 |

A command took 20,000 instructions of the program's own and takes 14,600; Rust's 8,000. How many are sent at once is not the reason: 25 here and 22 there. Other programs with cells were not measured.

## Functions in lists and in values (2026-12-29)

A grammar made with `parser` is a value that holds a list of functions, so nobody knew what `oneOf` calls. `Term.Held` makes values of what such a value holds, and `Term.Copy` makes a copy of a function for each list of
known functions, one for each rest of it. The JSON grammar has no unknown call left. JSON of 9.4 MB, in ms, best of 7:

| | |
|---|---:|
| Before | 214 |
| Functions that values of the program hold are known | 176 |
| Lists of them too | 132 |
| And what is wrong is a chain and no list (`parser`) | 112 |
| The same by hand, as functions that call each other | 83 |

The 18 programs in `bench` come out the same, byte for byte. The compiler's own C is 1 % larger, and making it takes 1 % more instructions.

Found by Codex in the first version: a value that is computed when it is read has to be moved whole or not at all, or others see when its parts are computed.
