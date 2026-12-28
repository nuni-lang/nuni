# A proposal for `nuni profile`

For discussion, 2026-12-27. No part of this command has been built. The [language review](foundations.md)
explains why I would do this before porting much of the compiler.

**First question to answer — where did my program copy a list it could usually change in place?**

A programmer should be able to run the real program with the input that made it slow, find the line worth
looking at, change it and check the difference. They should need to know neither C nor the details of Perceus.
If the report sends them to `List.nuni` for every push, we have failed.

Read [the example](#a-small-case-to-keep-as-a-test) and [the decisions](#decisions-for-review) first.
For implementation, see [what to count](#count-one-thing-precisely), [where to attribute it](#getting-back-to-the-right-line),
[thread and process lifetime](#runtime-and-process-lifetime) and [the tests](#how-to-decide-whether-it-works).

## The two programs that need it

- In `tally`, each request used `List.push` to add a hit to a list in a `Cell`. Each push copied all the previous
  hits. In the [server experiment](channel.md), 12 cores handled 11,000 requests/s that way and 550,000 with a
  bounded queue drained once a second. The queue also settled what to do when the writer falls behind.
- In the [compiler](friction.md), a parser sometimes needed a position from the old state after a rule ran. This
  kept the old list of nodes alive, so the rule's first push copied it. Keeping just the position could avoid it.
  Some cases are optimized today. A program that still needs the old list is a perfectly good program too.

Both problems look like time spent in the allocator or a memory copy in a native CPU profile. The useful
answer is which expression in the program did how much copying, and what the runtime knew at that point.

## A small case to keep as a test

Save as `Main.nuni`. This deliberately uses a cell where a local list would do, to make the old value shared.
There is one writer and no contention.

```nuni
module Main exposing (main)

import Cell
import Console
import Task exposing (Task)


main : Task String ()
main =
    do
        items <- Cell.new []
        Task.forEach
            (\n -> Cell.update (\xs -> ( List.push n xs, () )) items)
            (List.range 1 1000)
        all <- Cell.read items
        Console.print (String.fromInt (List.sum all))
```

Proposed use and **illustrative output**. The counts were checked independently below. The command,
source attribution and wording are a mock-up.

```text
$ nuni profile Main.nuni
500500

List copies during updates
3,996,000 bytes in 999 copies

Main.nuni:13  main
    (\n -> Cell.update (\xs -> ( List.push n xs, () )) items)
                                 ^^^^^^^^^^^^^^

    List.push copied 499,500 existing elements in 999 copies.
    The first block could not be changed in place.
    The largest copy was 999 elements (7,992 bytes).
```

The first push has nothing to copy. The next 999 copy 1 through 999 existing integers. Their sum is
499,500. Each integer takes eight bytes on both targets. The 3,996,000 bytes are traffic over the whole run.
The finished list has just 8,000 bytes of elements. Both numbers exclude headers and spare capacity.

For this program, change `List.push n xs` to `n :: xs`. The sum is unchanged. For a caller that needs arrival
order, reverse once when taking the batch. A service also needs a bound and a decision about what happens
when it fills, which [`Channel`](channel.md) provides. Keep both versions of this test. The second should lose the
reported push copies. It still allocates and can copy data in other ways.

### What was checked

On 2026-12-27, on x86-64, both versions printed `500500` with `nuni run --release`. In temporary copies
of their generated C, immediately before `nuni_drop(l.block)` in `nuni_list_copy`, the following probe
wrote one row per copy to standard error. This is a way to check the example on a single thread.

```c
fprintf(stderr, "copy %zu %zu %d %d\n", n, n * width * sizeof(nuni_w),
        !nuni_unique(l.block), NUNI_BLOCK(l.block)->next != NUNI_EMPTY);
```

Recompiling with the normal release C flags and summing the rows gave these results. Both executables
still printed the same sum. The probe observes all calls to this helper in each program.

| Variant | Copies | Elements | Bytes | First block failed uniqueness | Multiple blocks |
| --- | ---: | ---: | ---: | ---: | ---: |
| `List.push n xs` | 999 | 499,500 | 3,996,000 | 999 | 0 |
| `n :: xs` | 0 | 0 | 0 | 0 | 0 |

This checked the arithmetic and the choice of helper. There was no timing measurement, source mapping,
thread aggregation or change to the checked-in runtime.

In real code the first question is often “Do I need the old list, or just something I can compute from it
before the update?” If the old version matters, the copy may be the right price. Moving a call that logs,
reads the clock or may fail can change the program. Never offer such a move as an automatic fix.

## The command

Proposed first spelling, following `run`. The forms below are sketches of the interface.

```text
nuni profile
nuni profile Main.nuni
nuni profile programs/compiler/src/Main.nuni check 1 library tests/run/AndAsValue.nuni
nuni profile -- path/to/input
```

The third form runs the front end from the repository root on a small, self-contained input.
As in `run`, arguments after the file go to the program. With no file, `--` marks the first argument.

- Compile with the optimizations of `nuni build --release`. Profile the program it runs. `NUNI_TIMINGS=1`
  already measures the compiler's phases. `nuni bench` answers how long something takes.
- Preserve `run`'s choice of entry, working directory, project environment, arguments, standard input, standard
  output, signals and exit status. Write the report to standard error, clearly separated from the program's
  own messages. A pipeline can still consume the program's output. Never reread its input or run it twice.
- Keep the instrumented executable and its C separate from normal builds. Include instrumentation and the
  source map in any cache key that can change their interpretation. Ordinary programs have no counters,
  extra arguments, registration, source table or conditional branch for profiling.
- At a normal finish show totals and the ten largest sites by copied bytes, with the remaining sites combined.
  Break ties by package, module, source position and operation. Print exact counts and a short description.
  Zero means “No list copies recorded by the update operations covered here.” It says nothing about total memory.
- Include counts for unattributed work. Mark a partial report, a saturated counter or lost samples prominently.
  A crash, hard kill or immediate exit may leave no report. Never turn a missing report into a clean zero.
  Never replace a program's failure with a successful profiler status.
- The first version can print at shutdown. An HTTP server needs a clean stop. Snapshots during a run and
  machine-readable reports can wait until there is a consumer. Keep the report local. No values, arguments,
  environment, request bodies or absolute build paths in stored data. Source excerpts can themselves be private.

## Count one thing precisely

Here is the proposed contract for the first report. See [lists](list.md) and `runtime/src/list.c`.

| Question | Definition |
| --- | --- |
| Event | One completed copy of the existing logical list by `nuni_list_copy` on the path through `nuni_list_own`. A list spanning four blocks counts once. |
| Elements | The `n` already computed in `nuni_list_copy`, from the current position to the end. Exclude any prefix that has been dropped. |
| Bytes | `n * width * sizeof(nuni_w)`. Count the inline words, including references. Do not recursively count what those references point to. |
| Cause | Did the first block fail the runtime's uniqueness test? Did it have a following block? Preserve both answers. |
| Operation | The actual surviving update, such as push, set or append. Keep the source expression when it is known. |
| Site | The source location and operation together. Aggregate specializations of that site, summing actual bytes even if widths differ. |
| Per site | Copies, total elements, total bytes, largest single copy in bytes with its element count, and totals by cause. |
| Whole run | Sum the sites, including internal and unknown sites. Report the largest sites and a remainder that reconcile to the totals. |

The two conditions can hold together. Use three disjoint categories so the totals add up.

| First block reusable on its own? | More blocks? | What to say |
| --- | --- | --- |
| No | No | The block could not be changed in place. |
| Yes | Yes | The update needed one contiguous block. |
| No | Yes | Both conditions applied. |
| Yes | No | No such copy. |

`nuni_unique` in `runtime/src/alloc.c` tests for a reference count of one. Static values, values shared
across cores and values belonging to another worker can also fail that test. “Two local variables hold
this list” would be an unjustified diagnosis. Record the result the runtime actually used. Do not read
a changing count again later to guess what happened.

**Coverage matters.** Today `nuni_list_set`, `nuni_list_push`, `nuni_list_append`, `nuni_list_without` and
`nuni_list_sort_int` can all reach `nuni_list_own`. Give the last two an internal category until their
origin is known. A source operation optimized into a different implementation need not produce an event.

Keep the following separate from this number.

- Growing a full unique block, moving an unused prefix out of the way and shrinking a block after filtering.
- Writing a new element, copying the right side of an append, copying a short tail under `::`, sorting
  scratch space and building a fresh result in a map.
- Copying values into shared storage in `runtime/src/copy.c`, moving pages between workers and retaining
  a large block through a small tail.
- Object allocations, allocator capacity, resident memory, elapsed time and CPU time.

A push can do several of these things. A copy counter can go down while peak memory goes up. Always check
the original workload again with an ordinary release build.

## Getting back to the right line

The engineering risk is keeping a useful source location through optimization. Try this before designing
a general profiler.

1. **Prove the count.** In a private build, count inside `nuni_list_copy` with no source attribution.
   Reuse the length and width already there. Validate the small case, a unique list and a list of records.
   Do not add an extra walk, take a reference or inspect the value after its last drop.
2. **Prove the location.** Put two pushes in one function, one on a shared list and one on a unique list.
   Trace the generated calls back through the compiler. Require the report to distinguish the two expressions.
   A function name alone is a useful intermediate result.
3. **Carry an origin.** `crates/nuni_core/src/ir.rs` has `Site` and per-expression byte ranges in `Body`.
   Capture file and range together before moving an expression between modules. Preserve the caller of
   a recognized library operation through specialization, inlining and lowering. A copied or moved instruction
   keeps its origin. If several source expressions become one and there is no single answer, show the
   enclosing function or “unknown”. Keep this metadata out of decisions about equivalence and optimization.
4. **Keep it through Low.** `crates/nuni_low/src/ir.rs` has `Func.site`. Its statements have no general source
   range. Try an origin associated with the few relevant operations in `crates/nuni_middle/src/lower.rs`.
   Check every pass that rebuilds them. A table keyed only by statement position goes stale as soon as a pass
   rearranges statements. Test against optimized code, including calls through partially applied functions.
5. **Emit a small number.** In `crates/nuni_c/src/c.rs`, look at `Op::Push`, `Op::Set` and `Op::Append`.
   For the profiled build pass a compact site number to the helper and down to the copy path. Give calls
   from the runtime an explicit internal site. A library wrapper that survives as one shared function may
   have many callers. Report its real location until the particular caller can be established.
6. **Render from the matching source.** Retain package, module, relative file, byte range, operation and
   attribution quality (expression, function, internal, unknown). Use the diagnostic renderer's rules for
   Unicode and columns. Keep just the needed line or validate the source before showing it. A file edited
   while the program ran must never get a caret from a different version.

Keep the meaning of an event independent of Rust data structures and generated C names. A future compiler
written in nuni should pass the same fixtures. A new general source-map format can wait.

## Runtime and process lifetime

- Start with one counter per site per thread that actually executes nuni code. Estimate
  `sites × bytes per counter × workers` on the compiler before choosing dense storage. Cap memory,
  account for profiler storage separately and fall back to sparse pages or an overflow bucket if needed.
  Use checked arithmetic and saturating 64-bit totals with an overflow flag.
- Accumulate locally. Merge each thread's counters once when it stops, or after it has been joined.
  Switching between fibers on one thread must not duplicate counts. Cover server cores, `List.parallelMap` workers and
  `Task.compute`, including work that continues after cancellation. Do not wait longer for a cancelled
  calculation just to print a complete report. Mark a partial result if workers are still active.
- Keep counters outside ordinary nuni objects. The profiler must neither change reference counts nor
  allocate through the paths it observes. Count copies that really happened, including retries in a cell
  update. They are work even if only one change was eventually committed.
- `crates/nuni/src/main.rs` currently uses `exec` for `run`. The simplest prototype keeps that behaviour
  and prints from the instrumented program after workers finish. Check `runtime/src/runtime.c`,
  `host.c` and `trap.c` separately. `Process.exit` and some failures use `_exit`. An `atexit` hook alone
  misses them. Never acquire locks, allocate or format a report from a signal handler.
- If preserving reports across immediate exits becomes essential, evaluate a parent with a bounded shared
  counter area. That introduces signal forwarding, child status and terminal handling. Demonstrate the need
  first. A pipe carrying a message for every allocation or copy is too intrusive for this workload.

## How to decide whether it works

| Trial | Required observation |
| --- | --- |
| Small cell program above | `500500` on stdout, 999 copies, 499,500 elements and 3,996,000 bytes for the push site under today's representation. |
| Prepend instead, and a local unique accumulator | Same sum. No copies attributed to the old push. Capacity growth stays outside this count. |
| Deliberately keep both versions, change one element | One logical copy when the old version really remains live. Consume both versions so optimization cannot discard one. |
| Several blocks, a dropped prefix, a record holding a string | Count the visible words once, including the pointer. Check the three causes with direct runtime fixtures. |
| Append with either side empty, append with a longer right side | No copy for the empty cases. Linking the right side contributes no bytes for its payload. |
| Two pushes in one function, two modules with the same function name, UTF-8 text | Correct expression or explicitly less precise attribution. No erroneous highlight in a different module. |
| Inlined helper, shared helper, two element widths, erased update | No invented caller. Sum by actual width. An eliminated operation contributes nothing. |
| Repeated runs on one and several cores | Deterministic totals for fixed independent work. For contended updates check invariants and report retries as work. |
| Piped input, arguments, failing task, `Process.exit`, timeout, SIGTERM | Output and termination semantics match the ordinary run. Check for absent or partial reports explicitly. |
| Limit on profiler storage and counters near overflow | No wrapping or unbounded growth. Visible loss of detail. |
| Build without profiling | No probes, site tables or instrumentation cost. Check generated C and cache isolation in both build orders. |

Then use the front end checking its own sources, a reconstruction of the old `tally` update and today's queue.
Keep inputs, compiler revision, CPU count and mode fixed. Record wall time, CPU time, peak resident memory,
binary size and profiler memory with and without counters. Include an allocation-heavy program that rarely
copies and one that copies frequently. On the latter, compare a coarse counter with full attribution.
Repeat on x86-64 and ARM. Report overhead even when the results are disappointing.

The first release earns its place when someone can locate a costly copy in a real application from the
report alone, make a change that preserves its results, and verify the gain without instrumentation.
Record measurements in the [performance log](perf-log.md) and confusing cases in [friction](friction.md).

## The other cost that nobody sees: work done again

Added on 2026-12-27, after some 100 modules of the compiler in nuni. The copies above are one of two costs there that the text of a program does not show.
The other is a call that runs far more often than its author thinks. Arguments are computed before the call, so this makes both steps, each time:

```nuni
State.map2 Pair (copy left) (copy right)
```

It is harmless alone. In the compiler, `copy` skipped what it had seen before, but only once it ran, and by then the work was made. So each level of a type doubled the
work, and at 30 levels memory ran out ([friction](friction.md)). A report on list copies would have said nothing of it, and a CPU profile only that `copy` is slow.

What would have found it is the number of calls: `copy` runs about a billion times for a type 30 levels deep. So the second report I would build is a
**count of calls**: the functions called most often, from which line, and how many calls each of those makes on average. It needs the same site table and the same counters for each thread,
and none of the questions about who holds a value. Its limits: a function that was inlined has no call to count and has to be named as such, and a large number is a question and not a mistake.

## After the first useful report

| Next question | What would answer it |
| --- | --- |
| What kept the list alive? | Compiler evidence of later uses, captures and ownership at the operation. Show a possible holder as a hint. Name a definite holder only with proof. |
| Where do allocations come from? | Count requested object bytes and allocations at construction sites. Distinguish reuse, allocator pages, shared storage and external libraries. |
| Why is memory still high? | Separate peak live data, reserved pages and process RSS. Sample retained blocks and the visible length of tails. Keep the cost of tracking lifetimes explicit. |
| Where is CPU time spent? | Map native samples to nuni functions and call sites. Evaluate existing Linux sampling tools before writing a sampler. |
| Why is a service slow while CPU use is low? | Measure waits for descriptors, timers, cell changes and available workers. Separate wall time waiting, time runnable and time executing. |
| Is work moving between cores unnecessarily? | Count transfers into shared storage, retries, wakeups and useful completions. Compare one core with many. |
| Can a team catch regressions? | Add a versioned report file and comparison of the same workload. Use relative paths and source identity. Avoid brittle limits on incidental compiler decisions. |

The longer-term report might say “The old list may still be held by `before`, read on line 151.” A count
cannot recover that name. A diagnostic that can show the later use and explain the trade-off would be
especially valuable. A confident but incorrect suggestion would be worse than the byte count alone.

## Decisions for review

1. Is a report about list updates useful enough on its own to ship as `nuni profile`? I would prototype it
   under that name and make its scope the first line of every report.
2. Does the first public version need source expressions? I would require them for direct calls to the
   supported operations. A function-only report is enough to evaluate the prototype.
3. Is a report on normal shutdown enough? I would begin there and measure the cost of supporting more.
4. What should come second? I would now say the count of calls above, as the compiler has met that case. After it, let the next unexplained case decide
   between allocation sites, retained memory and the reason a copy was needed.
