# Parallel pure work

`List.parallelMap` is `List.map` on all cores. Without it only servers use more than one: `Task.concurrent` over eight long
computations takes as long as one after another (5.34 s and 5.34 s); `List.parallelMap` takes 0.71 s.

## In code

```nuni
-- in List
parallelMap : (a -> b) -> List a -> List b
```

```nuni
check : Dict String Interface -> List Module -> List (Result (List Error) Typed)
check interfaces modules =
    List.parallelMap (checkModule interfaces) modules
```

It is `List.map` and gives the same list; only the time differs. It is no `Task`: nothing waits for the outside, and
values do not change, so no function can tell in what order the others ran. A program that calls `List.map` changes one
word.

In a server a long computation also keeps the other requests of its core waiting. For that there is

```nuni
-- in Task
compute : (() -> a) -> Task x a
```

which runs a function on another core while the task waits for it as for a file ([below](#a-long-calculation)).

Rejected:

- **A module `Parallel`.** One function does not need one, and next to `List.map` it is found.
- **`Task.concurrent` on several cores.** Its tasks share descriptors, scopes and cells, which stay with a core; and pure
  code would have to become tasks to run faster.
- **Making `List.map` parallel by itself.** Whether it pays depends on what the function costs, which nothing knows before.
- **`fork` and `join`.** They would add handles to a language where a function on a list says the same.

## How values cross

The caller waits until all are done, so what it holds cannot go away. That allows three things.

**Inputs are left alone, not copied.** While the cores work, each counts only the objects it makes, which have a mark in
their header. For all others it takes the count to be 0, which already means "not counted": top-level values are read by
all cores this way. So nobody writes to an input or frees it.

**Results change owner, page by page.** Counts are exact, so when a core has finished, its heap holds its results and
nothing else. Its pages become the caller's. No object is copied or touched.

**A result may hold a piece of an input**, which nobody counted. Each core goes through its own results once, all cores at
the same time, takes the marks away and notes every such reference; they are counted when all are done.

| Object | Who changes its count | Who frees it |
| --- | --- | --- |
| Input, while they run | nobody | nobody |
| Input, afterwards | the caller | the caller |
| Made by a core | that core, then the caller | whichever has it |
| In a `Cell` | nobody while they run, atomically otherwise | the last holder |

Measured on the real runtime (Ryzen 5900X, 12 cores and 24 threads, medians or best of 3), a tree of 2 M objects:

| | ns for each object |
| --- | --- |
| Go through it and add up its numbers | 3.7 |
| Build it | 5.5 |
| Copy it | 20 |
| Copy it to shared memory and drop that, as `Cell` does | 53 |

| Cores | Read a tree 4 times without counting | The same, counted atomically | Making a copy for each core, without reading it |
| --- | --- | --- | --- |
| 8 | 26 ms | 168 ms | 47 ms |
| 12 | 34 ms | 178 ms | 79 ms |
| 24 | 52 ms | 141 ms | 124 ms |

The results of 24 cores, 12.6 M objects: 341 ms if the caller copies them, 0.04 ms to take the pages.

So that the counts come out right:

- While top-level values that need each other are being computed, a call runs as `List.map`.
- The function and the list are held until the end, and dropped after that.
- The caller works too, so its results are gone through as well.
- An object found twice in the results is gone through once, and each reference to an input is counted.

The mark is one more test for each count. Only programs that use `parallelMap` have it (`NUNI_TEAM`), and take 5 to 6 %
longer on one core. The first version instead put all counts of the inputs aside before the start and back at the
end, which leaves the compiled code as it is. It was too slow where trees go from one call to the next: the six passes below took 214 ms on 12 cores,
153 with that work itself shared out, and 116 with marks.

## Memory

- Pages are 64 KB, each for objects of one size, so a core may leave some nearly empty. The caller lends its pages with room,
  and its empty ones, to the cores and gets them back with the rest, so that repeated calls fill pages instead of adding
  new ones. A page that is lent is off the caller's lists; a segment is only given back by the one that has all of it.
- Nothing is copied for each core, however large the inputs.
- An input is not updated in place, as it might be with `List.map`.
- The limit on the program's memory holds for all cores together, as in servers.

## Who runs what

- The caller wakes two others and begins at once, and each that comes wakes two more. One that comes when all elements are
  taken does nothing. A call costs 2 µs on one core, and 15 to 30 µs on 12 or 24, more than `List.map`. For cheap functions on short lists `List.map`
  stays the right one, and the documentation says so.
- Threads start at the first use and then sleep between calls. There are as many as a server would use
  (`NUNI_CORES`, the affinity, the cgroup).
- The list is cut into 8 parts for each core, and cores take the next one in order. One long part at the end is waited for.
- A `List.parallelMap` inside another runs as `List.map`, on the core it is on. So does one in a server's handler, as
  requests keep the cores busy already.
- Every core has the same large stack as the first, so deep recursion works there too.

## What others can see

A pure function can still stop the program (`Debug.todo`, a missing pattern, `Process.exit`), write with `Debug.log`, or read
the clock or a random number. One rule keeps all of these as they are with `List.map`:

> Before an element does any of them, it waits until every element before it is done.

Elements are given out in order, so all before it have begun, and none of them waits for a later one. The first error in the
list's order is the one shown, `Debug.log` writes in order, and if an earlier element never ends, neither does the program,
as with `List.map`. Functions that do this often gain nothing from more cores.

Running out of memory or stack is the exception: it ends the program at once, and may do so where `List.map` would
not have, since several elements are in memory together.

## Limits

- One list at a time, joined in the caller: a `Dict` made from the results is made on one core.
- The caller alone drops the input, which took 10 ms of 119 between two passes above.

## Measured

`bench/parallel`: a compiler for a small language reads 200 files, once with one call over the files, once with a call for each
of six passes, against Rust with rayon and Go. Median of 7 runs in ms, and peak memory in MB:

| Cores | nuni, by file | nuni, by pass | Rust | Go |
| --- | --- | --- | --- | --- |
| 1 | 314 / 30 | 326 / 159 | 135 / 23 | 278 / 51 |
| 2 | 180 / 33 | 228 / 187 | 78 / 23 | 197 / 75 |
| 4 | 105 / 39 | 157 / 178 | 48 / 25 | 125 / 75 |
| 8 | 69 / 50 | 125 / 173 | 33 / 30 | 96 / 108 |
| 12 | 59 / 61 | 119 / 177 | 29 / 34 | 91 / 127 |
| 24 | 57 / 104 | 122 / 200 | 29 / 48 | 101 / 184 |

By file it is 5.3 times as fast on 12 cores, Rust 4.7 and Go 3.0 times. We aimed at 8, which rayon does not reach either:
reading, writing and starting are a part of so short a run. By pass it gains 2.7 times. On one core `parallelMap` takes 5 to
6 % longer than `List.map`; we aimed at 5.

## A long calculation

`Task.compute` calls one function on a thread kept for that. The task that asked goes on when it is done, and meanwhile its
core has other tasks to run, so here nobody stands still as in `parallelMap`. The values still cross as above, without a copy:

- **Input.** The task holds the function until the end, and so all it reaches. What two hold is never updated in place, so
  the other core can read it while this one uses it too. The first plan was to copy it, 20 ns for each object on the thread that
  is not to be kept waiting.
- **Result.** The pages it is in become the asker's. Each keeps some memory though it holds little, so a small result (up to
  4,096 objects that leave three quarters of their pages empty) is moved out of them, at most some 0.1 ms.
- **Pages.** Those of these threads go back to them once they are empty. Otherwise each result would take new ones from the system.

A calculation cannot be stopped halfway: the program's code does not look whether it should. So a cancelled task
does not wait for it, its result is dropped by the thread that made it, and another thread takes its place, as it may never end. There are
as many places as cores, and at most four times as many threads. If a server ends while such a calculation still reads the memory of one of its
cores, that memory is not freed.

Programs that use it have the test for the mark, as those with `parallelMap`. A `parallelMap` in a calculation runs as `List.map`.

A server whose heavy requests take 38 ms each, three at a time, and eight clients that ask for something small (Ryzen 5900X, `--release`):

| Cores | Heavy requests | Heavy/s | Small ones, median in ms | 99 % |
| --- | --- | --- | --- | --- |
| 1 | in the handler | 27.8 | 107.92 | 158.01 |
| 1 | with `Task.compute` | 28.0 | 0.04 | 0.28 |
| 4 | in the handler | 53.8 | 0.04 | 35.89 |
| 4 | with `Task.compute` | 80.2 | 0.04 | 0.27 |

One core here is one for the requests and one for calculations. To ask for a calculation and get its result takes 12 µs. To make a tree of a million nodes there and get it takes 14 ms, and here 7.
