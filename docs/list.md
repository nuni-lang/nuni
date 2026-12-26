# Lists as blocks

`List` is the only sequence type. The same list supports pattern matching, indexing,
replacement and pushing at the end. The underlying blocks are private to the runtime.

## The value

A list is two parts, a block and a position in it: `(block, at)`. Its elements are the block's from `at`
to its `end`, then those of the list the block continues with, if any. `[]` is an immediate and 0.

A block is a header and elements side by side, each stored as its parts (`nuni_core::shape`), so a
`List Point` holds its floats inline. The header has: count; capacity; `used`, the first element in use;
`end`; the parts of an element and how many are pointers; `next`, the list it continues with.

One count per block, not per element. The block owns its elements from `used` to `end`.

## Operations

| nuni | What happens |
|---|---|
| `case xs of x :: rest` | read at `at`; `rest` is `(block, at + 1)`, or the next list at `end` |
| the same, sole owner, `xs` dead after | the element is moved out and `used` goes past it |
| `x :: xs`, room before `at`, nothing there in use | written in place; if others hold `xs`, only an `x` without pointers |
| `x :: xs`, sole owner, no room | moved to a block twice as large |
| `x :: xs`, otherwise | a small new block that continues with `xs`, or copies a short scalar tail |
| `f x :: map f rest` | the worker is given a builder in place of a hole, and pushes at the end |
| the same, ending in an existing list `ys` | the last block continues with `ys` |
| the same, ending in a literal such as `[hi]` | the builder adds the remaining elements to its block |
| `xs ++ ys` | in place after `xs`, copied first if others hold it; if `ys` is the longer, `xs` continues with it |
| `List.get i xs` | check the bounds, walk past preceding blocks and read the element at its position |
| `List.set i x xs`, `List.push x xs` | reuse a uniquely held single block, moving to its front if half is unused, or growing it and keeping the room there is at the front. Otherwise copy the elements into one block |

## Compiler support

- `shape.rs` represents a list by its block and position, including inside another value.
- `builders.rs` turns recursion under `::` into a loop that fills one block from the front.
- `refill.rs` allows map and filter to reuse their input block when the caller owns it exclusively.
- `whole.rs` replaces loops that survive fusion and only count or append lists by one operation a block at a time.
- `List.sortWith` merges sorted runs by position into one new list per pass.
- When `specialize.rs` can see that `List.sortBy` reads an `Int` directly (the element itself,
  as in `List.sort`, or one field of a flat record), the runtime sorts stably by the bytes that
  vary, least significant first. It reuses a uniquely owned block and one scratch block.
  Other keys and custom comparisons keep the implementation in nuni.

## Known costs

- A short tail keeps its whole block alive. Copy the tail out when it is a small part of a large block
  and its last use is storing it; measure before adding this. 3,000 last elements of lists of 20,000 take 538 MB,
  with cells 115. A filtered list does not: it is moved when it is under a quarter of its block.
- `List.get` in a list of many blocks, as one built with `::` on shared tails, walks them each time.
- Tiny lists and tails shared by many lists were 10 to 25 % slower in the hand test.
- Memory: up to twice the elements' size after growing.

## Evidence

Hand-written C, `-O2`, best of 5, cells against blocks: walking 100k scattered elements 15x faster, 1M
scattered 110x, in order 1.1x; 100k records updated in place 3x; map into a new list 1.15x; filter 1.2x; a
list of 3 mapped 1.1x, filtered 0.8x; lists of 1 and 3 made and freed 0.75x and 0.9x; built with `::` 0.72x;
Queens 0.76x; a read by index 3 ns; a push 2.4 ns.

## Found while building

- An element with pointers may hold the very list it is put before (`Node xs :: xs`). In a block others hold it would
  hold its own block, and never be freed. Found in review, by neither the suite nor 300 random programs, as the
  interpreter puts every element in a block of its own.
- A list a function ends with, as `[hi]` ends `List.range`, is added to the block being built. As a block of its own it
  kept every such list from being written in place: Points 11.4 to 9.3 ms.
- Sorting by position, without a list per element: Sort 25 to 12 ms, SortedWalk 19 to 9 ms.
- `length` stays a fold, so that it fuses; without `whole.rs` a loop up to `List.length xs` is quadratic. The same
  for `xs ++ [ x ]` in a loop: 20,000 took 289 ms, now 2.6.
- The Arrays benchmark takes 6.2 ms on lists, 6.9 on the `Array` there was, 5.2 in Rust.
- Queens is the worst case, tiny lists sharing tails: 13 % slower than cells and 24 MB for 14, and faster than Rust's
  `Vec`. Accepted.
- Growing a list at its end must keep the room at its front, and the other way round: dropping it made
  `List.push x (x :: xs)` in a loop quadratic, 12.9 s for 100,000 turns, now 4 ms. Found in review.
