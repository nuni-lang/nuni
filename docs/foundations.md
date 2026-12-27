# nuni before self-hosting

A review for discussion, 2026-12-27, against `600c9ea1`. The [design](design.md) records what is settled.
It is kept as it was written, by Codex, for its reasons: what was decided after it is in [Before the freeze](freeze.md), `Queue` is
[`Channel`](channel.md) since, and the front end in nuni that it speaks of was removed. The proposal for [`nuni profile`](profile.md) is open.

**I would start porting one demanding compiler pass now and keep the Rust compiler as the reference.**
I would commit to replacing it only after the new implementation has shown that it can represent large
programs efficiently, explain its costs, handle bad input and reproduce itself.

There are two separate questions here. Would I choose nuni to write a service? The answer depends in part
on concurrency, cancellation, packages and operating a service when something goes wrong. Would I choose
it to write a compiler? The answer depends much more on representations, cheap state transitions and
the ability to check that a transformation preserved the program. The front end already written in nuni
uses neither `Cell` nor `Queue` for its work. Deciding the name of a channel needn't delay the compiler.

For a short review, start with [the decisions](#questions-to-take-to-a-design-review).
The evidence is split between [the example](#an-example-i-would-show-people),
[performance](#the-biggest-weakness-is-predicting-cost),
[concurrency](#cell-queue-and-the-meaning-of-sharing),
[smaller language decisions](#smaller-decisions-worth-taking-while-the-language-is-in-alpha)
and [what to prove before switching compilers](#what-i-would-prove-before-switching-compilers).

## What I would want nuni to be known for

A small, statically typed functional language for servers and command-line programs. Write the obvious
program with immutable values. Compile it to native code. Process more data than fits in memory, use all
the cores when the work allows it, and find out where the time and memory went.

Three things would make me choose it.

1. **I can read the whole program.** A small expression language, types I can infer from a few lines,
   and function signatures that say what a call expects and how it can fail.
2. **The usual way of writing it handles the hard cases.** Exhaustive matches, bounded work, cleanup on
   cancellation, useful errors and limits expressed in the units of the problem.
3. **The obvious solution is usually fast.** The compiler can reuse memory behind immutable values.
   When it can't, I can find the reason without reading C or learning the compiler's reference counting rules.

Elm's syntax is an advantage. Keep the familiarity. What distinguishes nuni is how much native work a
small functional program can do, and how little the programmer has to manage to get there.

## An example I would show people

Read paths from standard input, count lines in up to eight files concurrently and write one JSON record
per file in input order. Limit a path line to 4 KB and a line in a file to 1 MB.

```nuni
module Main exposing (main)

import Console
import File
import Json
import Path exposing (Path)
import Sink
import Size
import Stream
import Task exposing (Task)


main : Task String ()
main =
    Console.stdin
        |> Stream.linesUpTo (Size.kilobytes 4) "path too long"
        |> Stream.map Path.from
        |> Stream.mapTask 8 countLines
        |> Stream.map Json.encode
        |> Stream.into (Sink.lines Console.stdout)


countLines : Path -> Task String { path : Path, lines : Int }
countLines path =
    File.stream path
        |> Stream.mapError File.errorToString
        |> Stream.linesUpTo (Size.megabytes 1) "line too long"
        |> Stream.fold (\_ n -> n + 1) 0
        |> Task.map (\lines -> { path, lines })
```

This ran on three documents in the repository. The counts reflect the files at the time.

```text
{"lines":37,"path":"docs/status.md"}
{"lines":191,"path":"docs/design.md"}
{"lines":203,"path":"docs/native.md"}
```

A missing file gave a message and exit status 1. The stream owns the files it opens and cancels other
work on failure. Output already written stays written. `mapTask` limits outstanding tasks and preserves
result order. It makes no promise of eight CPU cores. `linesUpTo` limits individual lines, and like
`Stream.lines` it replaces invalid UTF-8. A strict text reader would be useful for inputs where that
would silently change the data.

The important part is how many decisions are visible in these few lines. Change the number of files in
flight, the line limits, the transformation or the output separately. The same operations apply to
a compressed log, a process's output or an HTTP body. [Streams](streams.md) deserve a leading place
in the introduction to nuni.

## What I would keep

| Area | What works | What to protect |
| --- | --- | --- |
| Language | Strict evaluation, expressions, pipelines, functions as values, currying, records and record updates | Small syntax, clear evaluation order and useful type inference |
| Types | Custom types, exhaustive patterns, extensible records, opaque module boundaries, [classes](classes.md) and [`do`](do.md) | Small concrete types for meaningful distinctions. A decoder, parser or inference computation can have its own steps. |
| Errors | `Maybe` for absence, `Result` for a reason, `Task x a` for work that can wait | Keep failure visible. A discarded non-unit result in `do` needs `_ <-`. |
| Data | One `List` with patterns and indexing, unordered `Dict` and `Set`, UTF-8 strings and separate bytes | Fast ordinary code, with costs documented where representation matters |
| Memory | Native code through C, Perceus reference counting, reuse of unique values, small products held inline | Changes in place without a second mutable API. Check memory as well as speed. |
| Parallel work | Servers distribute connections. `List.parallelMap` divides CPU work. `Task.compute` lets an event loop proceed during a long calculation. | Keep [the distinction](parallel.md) between overlapping waits and dividing computation explicit. |
| Data at boundaries | Type-directed JSON, explicit decoders when the shape needs work, common streams and sinks | Use the same records across formats where their meanings agree. Keep sizes and resource lifetimes visible. |
| Library | `Duration`, `Instant`, `Size`, `Path`, `Url` and a useful native base for packages | Grow from programs that need something. Keep C inside nuni and packages in nuni. |
| Tools | One command for builds, tests, benchmarks, formatting, fixes, packages, documentation and [editors](editors.md) | One set of diagnostics shared by the terminal and editor. `--watch` already supports check, run, build, test and bench. |

nuni is still in alpha on Linux, x86-64 and ARM. [Status](status.md) and the [native library plan](native.md)
describe what is available. A language this small can be compelling with a few excellent, compatible libraries.

## The biggest weakness is predicting cost

Consider `{ state | items = List.push item state.items }`. The programmer sees a new state and a new list.
The compiler can reuse both when nobody still needs the previous values. A later read of the old state
can keep the old list alive. Repeating a full copy on every push turns a linear loop into a quadratic one.
The source still looks reasonable and the result is still correct.

Some historical results in the [performance log](perf-log.md) and [channel experiment](channel.md) show the size
of the problem. The first three are compiler improvements on specific loops. The last changed the program.

| Workload | Earlier | Later |
| --- | ---: | ---: |
| 200,000 pushes into lists held in a record | 20 s | 0.01 s |
| 400,000 state changes where a result kept the old state alive | 5.9 s | 0.03 s |
| 200,000 appends with a length query in one branch | 11 s | 0.005 s |
| Server adding hits, 12 cores, shared push then bounded queue drained once a second | 11,000/s | 550,000/s |

The successes are real. So are the gaps. In the recorded 210 MB row-processing workload, nuni took
185 ms and 4.7 MB, against 225 ms for hand-written Rust and 444 ms for Go. On 100 million numbers through
four stream stages, nuni took 495 ms, against 19 ms and 68 ms for single loops in Rust and Go. The two
workloads ask very different things of streams. Track both. The small benchmarks and `bench/compiler`
also answer different questions from the front end checking itself.

Even a worker that appears idle can be expensive. In the [PostgreSQL comparison](postgres.md), cores
kept waking for connections they had once used. Asking for notifications only while waiting improved the
ten-core, ten-connection result from 72,400 to 83,500 requests/s in the repeated comparison. Go reached
105,600 and Rust 135,000 in that run. Copy counts alone cannot explain scheduling delays.

**Recommendation.** Build the first useful [`nuni profile`](profile.md) around observed list copies.
Then pursue allocation sites, retained memory, source-level CPU samples, time spent waiting and wakeups.
Keep the original speed and memory goal of C, Rust and Zig, with Go as the floor. Use ordinary application
workloads, realistic concurrency and inconvenient inputs alongside small loops. State where the target is missed.

### What one List should promise

Keep [one sequence type](list.md). Give a programmer a cost model for the common ways of building, reading
and keeping it. Make these cases part of regression tests.

| Operation | What can surprise someone | What to test |
| --- | --- | --- |
| Repeated `push` and `set` | A shared list or one spanning several blocks may be copied into a single block. | Unique local accumulator, old versions retained, state in a record, state stored in a cell |
| `get` and length | Finding a position may walk preceding blocks. Construction history matters. | Repeated indexed reads after pushes, shared prepends, concatenation and dropping a prefix |
| Keeping a tail | A small tail may retain a large block. The list notes record a 538 MB example. | Peak and retained memory when keeping the last few elements of many large lists |
| Nested updates | Taking apart a record or a result can extend the lifetime of its fields. | Change one row in a grid or one table in compiler state, with and without later reads |
| Functional pipelines | A transformation may materialize intermediate lists. | Compare a pipeline with a simple fold on the same input, including peak memory |

Document which costs are guaranteed and which depend on optimization. I would investigate a pure FIFO
for graph walks only when an actual algorithm makes a convincing case. A private pair of lists is a
reasonable first experiment. A second public sequence type has a lasting cost.

## Cell, Queue and the meaning of sharing

| I need to… | Reach for… |
| --- | --- |
| Keep the state of a computation that owns it | A value passed to the next call, a fold or a record update |
| Run work that waits, possibly failing | `Task x a` |
| Process a potentially large succession of inputs | `Stream x a` |
| Give values to an output | `Sink x a` |
| Read and change one value shared by tasks | `Cell a` |
| Hand pending items from independent producers to consumers | `Queue a`, for which I prefer the name `Channel a` |

If the input already forms one stream, try `Stream.mapTask`, `Stream.buffer` or `Stream.merge` first.
They already manage the lifetime of the work. A shared queue earns its place when unrelated requests
can arrive while a worker is doing something else.

### Keep Cell

Two requests can both read 10 and each write 11. `Cell.update (\n -> ( n + 1, n + 1 )) visits` makes
the increment and the returned count one operation. `Cell.wait` goes further. Its function can answer
`Nothing` to wait, or `Just ( newState, answer )` to change the state and return a result in one operation.
`Sink.open` uses this to give one writer at a time its turn.

The public interface is small. The hard parts are in `library/core/src/Cell.nuni` and `runtime/src/cells.c`.

- The callback can run several times if another update wins. Keep work that must happen once outside it.
  For example, generate a token once, then insert it in the callback. Say this prominently in the help for
  `update` and `wait`. The runtime can eventually serialize writers to ensure progress.
- A change makes all current waiters eligible to try again. A hundred tasks waiting for one free connection
  may all wake. PostgreSQL uses a line of waiting borrowers with an individual cell for each seat. One
  return can wake just the borrower getting that connection. Measure before generalizing this machinery.
- The cell holds shared data. A change can have very different copying costs from a local update.
- Reference cycles through a cell matter. The module warns that a cell held by its own value can leak.
  The [design notes](design.md) also say the type checker refuses it. I checked a counterexample by
  type-checking a cell initialized with `Task.succeed ()`, then storing `Cell.read cell |> Task.map (\_ -> ())`
  back into it. The checker accepted the task capturing the cell. This checks the type rule only.
  Reconcile the two descriptions and test reclamation separately.

### What Queue does today

`library/core/src/Queue.nuni` implements a **bounded FIFO shared by tasks**, entirely in nuni. A `Cell`
holds a count and two lists. Put items on the front of the back list, then reverse it when the front
runs out. This avoids pushing onto the end of a shared list. It adds no queue-specific runtime primitive.

| Today | Behaviour | Possible name |
| --- | --- | --- |
| `Queue.new n` | Space for at most `max 1 n` items. Zero still makes a buffer of one. | `Channel.new` |
| `Queue.put x q` | Wait for room, then add `x`. | `Channel.send` |
| `Queue.offer x q` | Add if there is room, otherwise return `False` immediately. | `Channel.trySend` |
| `Queue.take q` | Wait for an item and remove the oldest one. | `Channel.receive` |
| `Queue.takeAll q` | Remove everything currently available in FIFO order, possibly nothing. | `Channel.drain` |

A capacity of two, putting A and B, offering C, taking one, putting C and draining gave
`(False,"A",["B","C"])`. Draining again gave `[]`. An empty timed take gave `Nothing`.
FIFO describes items. It promises neither fairness among waiting workers nor the order in which their
work will finish. Each removed item goes to one consumer. There is no broadcast, persistence,
acknowledgement, automatic retry or close operation.

A pure FIFO would return a new collection and leave the original available. That is useful for a
breadth-first search. Here the callers share a handle and all operations return tasks. **I would rename
it to communicate that distinction**, keep the bound mandatory and keep the implementation in the library.
`Queue` is an accurate name for the ordering. `Channel` better explains the concurrency, but might suggest
closing or a zero-capacity rendezvous to some readers. State precisely what it does. The names above are
a sketch for discussion. If accepted, migrate examples, both front ends' module lists and hints, tests,
packages and documentation together during alpha.

- In `programs/tally/src/Counter.nuni` requests offer hits. The writer drains a batch once a second and
  at shutdown. The limit is 300,000 queued hits. The server can return 503 when it fills. A bound on
  items alone cannot bound the bytes in each item, a batch already being written or producers waiting to put.
- In the same file a second queue of capacity one holds exclusive access to state while a database write
  runs. The state has to be returned even if the task is cancelled. This is a different need from sending
  hits. A cell update callback cannot itself wait for a database. The current program protects its write
  with `Task.finally (write counter) (Task.succeed ())`. That takes knowledge I would prefer to remove.
- In the PostgreSQL package a task named `forever` creates an empty queue and waits for an item nobody
  will send. That makes a case for `Task.never`, a cancellable wait without a result. Check for a second
  use before expanding the API.
- `size` and `isEmpty` give snapshots that can be stale before the next operation. Keep decisions atomic.
  Add closing and end-of-input semantics only when a finite producer needs them. If that happens, decide
  what blocked senders, remaining items and waiting consumers each see.

### Revisit cancellation before adding more primitives

A timeout directly around `Queue.take` can return an item or time out while waiting. A `Task.map` on the
result preserves that handoff. Once a later step has started, cancellation cannot undo the previous take.
A test that took D and then slept inside a timeout gave `Nothing` and left the queue empty. This distinction
belongs in the examples for `Task.timeout` and `Queue.take` as well as [the notes on races](friction.md).

The harder case is borrowing a resource. This deliberately problematic example has a producer so it ends.

```nuni
module Main exposing (main)

import Console
import Duration
import Queue
import Task exposing (Task)


main : Task String ()
main =
    do
        jobs <- Queue.new 1
        let
            produce =
                do
                    Task.sleep (Duration.milliseconds 100)
                    Console.print "producing"
                    Queue.put "A" jobs

            borrow =
                Task.bracket (Queue.take jobs)
                    (\item -> Queue.put item jobs)
                    (\_ -> Console.print "using")

            limit =
                do
                    result <- Task.timeout (Duration.milliseconds 5) borrow
                    Console.print (Debug.toString result)
        _ <- Task.concurrent [ limit, produce ]
        rest <- Queue.takeAll jobs
        Console.print (Debug.toString rest)
```

The observed order was `producing`, `Nothing`, `["A"]`. The task did not print `using`. The timer won,
but the caller had to wait for the producer and the release. Without that producer, the protected
acquisition could wait indefinitely and delay graceful shutdown. The [PostgreSQL notes](postgres.md)
record the same difficulty. `Task.bracket` documents it today. The pool registers a seat immediately,
installs cleanup, then waits in the cancellable body.

Protecting acquisition prevents cancellation between obtaining a resource and installing cleanup.
Simply removing that protection can lose a connection. I would first look for a small way to express
a cancellable wait followed by a protected transfer of ownership. Test cancellation before the wait,
while waiting, at the handoff, during use and during release. Check failure, nested timeouts and server
shutdown too. Require exactly one return or disposal for each successful acquisition, no lost items while
waiting and no stranded waiters. Keep `Task.bracket`'s existing guarantees for callers that rely on them
until there is an approved design. Defer general mutexes, semaphores and detached task handles.

## Smaller decisions worth taking while the language is in alpha

These are recommendations to examine separately. Each has a cost for existing programs. Give any
language change its own examples, alternatives and approval before implementation.

| Today | My judgment | What would settle it |
| --- | --- | --- |
| Integer division, `modBy` and `remainderBy` give zero for a zero divisor | My strongest objection among the scalar primitives. A plausible zero can silently corrupt a calculation. | Compare an explicit checked operation with a clear runtime failure and the current total operation. Look at actual callers, constant folding and interpreter agreement. Decide all three together. |
| `List.set` and `List.update` ignore an out-of-bounds index | Useful for some application code. Dangerous when an invalid index means a compiler bug. | Start with a private checked table in the compiler. Add a checked library operation if several callers need it. |
| `String.words ""` gives `[""]` | I would expect `[]` for empty or whitespace-only input. | Check both cases and existing parsers. Document any intentional exception. |
| Unordered `Dict` and `Set` ask for `Ord` on keys | Ordering is surprising at the public boundary. It serves a purpose in the implementation. | Handwritten equality or ordering can require a tree fallback. A replacement must respect custom equality, hash collisions and existing speed. Keep `Ord` until a simpler contract actually works. |
| Local bindings cannot shadow module-level names | The compiler repeatedly had to choose worse names. | Collect the cases, try qualified names and smaller modules, and weigh a narrower rule against ambiguity, refactoring and diagnostics. |
| Tuples stop at three | Keep this. Named records explain larger groups and work well with codecs. | Revisit only for a concrete use where records fail. |
| UTF-8 errors depend on the reader | Whole-file reads can reject malformed text. Streaming lines and text can replace it. | Make that difference visible in help. Try strict streaming with a character split between reads, a bad byte and truncated input. |

### Errors and composition

The pattern in `programs/watch/src/Main.nuni` is typical. `File.read` needs `Task.mapError`, then
`Json.decode` needs `Result.mapError` and `Task.fromResult` before the next asynchronous step. Converting
to text is sensible at the command boundary. Inside a library, keep enough information for a caller to
recover or add the name of the file and operation.

Before changing the language, try small helpers for adding context and processing a list until the first
failure. `programs/compiler/src/Try.nuni` already supplies `each` and `all`. Evaluate whether these belong
in `Result`. Compare with code that must collect every diagnostic, where stopping at the first error is
the wrong behaviour. The [front-end experience](friction.md) found little benefit from error unions.
A service combining files, a database and the network would be a better test.

I would also preserve the distinction between the cost of `do` and the cost of the type around a step.
The [experiment](do.md) compiled a task and its hand-written chain to equivalent C. Rewriting inference
to wrap its function type so it could have a `Chain` instance cost about 7% for the front end. Keep that
workload when improving the optimizer. A language feature should earn a place through repeated use in
real programs and a library attempt that fell short.

## What I would prove before switching compilers

### 1. Keep different kinds of identifiers apart

The Rust compiler's `crates/nuni_base/src/index.rs` pairs each table with its own identifier type.
`crates/nuni_low/src/ir.rs` distinguishes functions, blocks, variables, globals and constants.
In `programs/compiler/src/Infer/State.nuni`, `bindMono : Int -> Int -> Infer ()` takes a binder and a
type slot. Reversing them is legal according to that signature.

This is a complete small experiment with the existing language. In the compiler the result would still
be `Infer ()`.

```nuni
module Main exposing (main)


type BinderId
    = BinderId Int


type TypeId
    = TypeId Int


bindMono : BinderId -> TypeId -> ( Int, Int )
bindMono (BinderId binder) (TypeId tipe) =
    ( binder, tipe )


main : String
main =
    Debug.toString (bindMono (BinderId 7) (TypeId 8))
```

The example printed `(7,8)`. Swapping the two arguments produced a type error at each one.
A single-constructor type around an integer can occupy one integer slot under the rules in
`crates/nuni_core/src/shape.rs`. Check generated layouts and actual cost on a representative pass.
The Rust indices are 32 bits and nuni's `Int` is 64 bits, so a flat representation still has a memory cost.

Try a private typed table built on `List`. Let the table issue its own identifiers and keep constructors
private where practical. Test a mistaken index and an index from another kind of table. Distinct types
alone cannot detect a stale identifier or two different tables of the same kind. Preserve deliberate
parser recovery while making an impossible lookup distinguishable from a valid missing value.
Today some inference lookups default to `Broken` or a unit scheme. Audit those uses before copying the
pattern into the backend.

### 2. Represent a graph once

`tests/run/doubling.nuni` repeatedly pairs the previous value with itself. At depth 30 a type written
as a tree has over a billion leaves. A graph needs roughly thirty distinct levels. The Rust compiler
shares repeated types. `programs/compiler/compare.py` explicitly excludes this input from the default
type comparison. It has other exclusions too. Review the actual list as each limitation is addressed.

Use the typed table experiment to store each distinct type once, with identifiers for its children.
Ensure equality, substitution, diagnostics and printing also avoid revisiting the whole expanded tree.
Start at small depths, record visits, memory and output size as the depth grows, then try the existing
case under limits. Require the same usable result as Rust and put it back into routine comparison.
Check deep paths and wide branching separately. Compact storage alone cannot bound a traversal.

### 3. Port a pass with real decisions in it

I would try the field-read optimization in `crates/nuni_middle/src/early.rs`. It is related directly to the
costs in the profiler proposal. It decides when a field can be read earlier so an update can reuse storage.
That involves control flow, uses of values, rewriting and limits on moving calls. A straight translation
of the whole backend would make mistakes in the basic representation expensive to undo.

1. Freeze a small set of real inputs to that pass and the facts it needs from preceding passes. Include
   a record update, a conditional use of the old record, an update in a loop and a call that must stay put.
2. Implement the transformation in nuni, privately. Include a graph traversal and repeated table updates.
   Start with fixtures. Avoid making a permanent public interchange format for this experiment.
3. Compare decisions with Rust. Where two legal outputs differ, compare their behaviour. Run the existing
   intermediate checks and interpreters where possible. Check return values, failures, evaluation order,
   reference ownership and what the final code prints.
4. Measure representative module sizes, then double them. Track time, peak memory, visits and copies.
   Compare development and release correctness. Use release for speed. Keep the simpler representation if
   it meets the target. Record a new primitive as a proposal only if the ordinary solution demonstrably fails.

### 4. Handle bad input as deliberately as good input

A self-call in tail position runs as a loop. Other recursion can exhaust the stack. Exercise deep syntax,
nested types, mutual recursion and long chains in graphs. Use work lists or explicit bounds where input
controls the depth. A compiler should give a useful limit diagnostic and a location for the offending
input. The [specification](spec/00-introduction.md) and the invariants in [design](design.md) are the
starting point.

Keep comparing tokens, trees, types of expressions, diagnostics, fixes and locations on good programs,
deliberately invalid ones and randomly damaged files. Save a small reproducer for each disagreement.
Neither implementation is automatically right. For instance, [evaluation](spec/08-evaluation.md) says
function equality can get through the checker. Today's checker rejects `identity == identity` because
functions have no `Eq` instance. Reconcile the prose, examples, tests and both implementations.

### 5. Reproduce the compiler and keep an independent check

| Step | Evidence to keep |
| --- | --- |
| Seed | Pin a known Rust-built compiler, source revision, runtime, core library, package locks, target, flags and C toolchain. Document how to rebuild from a clean checkout. |
| First build | The seed builds the compiler written in nuni. Use that compiler to build the same sources again. |
| Fixed point | Have the second compiler build a third. Compare second and third generated C with the same inputs, ordering, paths and settings. Explain every difference. Compare binaries when the native toolchain is reproducible. |
| Independent checks | Run conformance, invalid input, package, host, interpreter, native and sanitizer checks, on x86-64 and ARM where applicable. Compare outputs against the independent Rust path. An identical rebuild can repeat the same bug. |
| Evolution | Keep the previous working compiler able to build the next one. Introduce support for a new feature before relying on it in compiler sources. Test the documented recovery path without a warm cache. |

**Decision today.** I am comfortable proceeding with the next limited port. I would keep Rust available
until the graph case, compiler checks, repeatable builds and regression measurements are convincing.
Self-hosting still leaves a native runtime and a C toolchain. Decide separately whether the CLI, package
resolver, editor support and build driver move at the same time. No advantage comes from changing all
of them in one step.

## What would make the language compelling in daily use

In priority order, with the compiler work proceeding alongside it.

1. **Explain performance.** Build [the copy report](profile.md), use it on the compiler and a service,
   then choose the next measurement from a question it could not answer. Keep costs out of ordinary builds.
2. **Make runtime failures actionable.** Start with the nuni function and source location for stack exhaustion
   and other traps when available. Investigate a bounded way to inspect which tasks are running, waiting or
   cleaning up in a stalled service. Protect application data in reports.
3. **Make experimentation easy.** Keep improving small edit and rebuild times on large projects. Measure
   the existing development cache and watch mode first. Consider running a single expression cheaply,
   then a REPL if repeated exploration warrants it. Make library and package documentation searchable
   with working examples checked in CI. Preserve the single tool and editor experience.
4. **Finish a coherent backend toolkit.** Follow the existing work on PostgreSQL, SQLite records and HTTP.
   Prioritize interoperable packages for structured logging, identifiers, configuration, Redis, WebSockets,
   metrics and tracing, authentication and database migrations as real applications need them. Check what
   each package already does before adding a new one. Use native support only where nuni needs it.
5. **Test the design at application scale.** A durable job service would exercise transactions, bounded
   concurrency, recovery after a crash, cancellation, retries, shutdown and monitoring. An in-memory channel
   alone cannot provide durability. A collaborative application with live updates would test slow subscribers
   and disconnections. A database-backed service with authentication, migrations and background jobs is
   another good choice. Pick one and keep it alive through several changes.

I would spend little time on syntax for its own sake, public memory management, a general mutable collection
family, explicit threads, macros, inheritance, exceptions or a larger hierarchy of abstract classes.
The existing record, union and function vocabulary should get a fair trial on the difficult programs first.

## Questions to take to a design review

| Question | My starting position | Evidence that would change it |
| --- | --- | --- |
| What should be the first profiler milestone? | Exact update-copy counts with expression locations for direct calls | A trial on the compiler showing that another cost dominates and the report suggests no useful action |
| Should `Queue` become `Channel`? | Yes, with the same bounded semantics and explicit help on closure and zero capacity | Readers reliably predict the current API, or the new name creates stronger misconceptions |
| Where should cancellable borrowing live? | Try a library solution with a small protected handoff | Cancellation tests demonstrate a race that only the runtime can close |
| Is one list sufficient for compiler tables? | Try a typed private wrapper and retain the public collection model | Repeated copying or excess memory after representative optimization, with a better measured alternative |
| What would justify another language feature? | Repeated friction in different real programs and a failed library solution | A correctness hole that needs immediate attention |
| When can Rust cease to be the primary compiler? | After the graph, deep-input, pass, bootstrap and independent comparison checks above | A specific failure should keep the reference path available while it is fixed |

For the meeting I would settle the first profiler experiment and which compiler pass to port. Keep the
API questions as independent decisions. Record measurements in [perf-log](perf-log.md), awkward cases
in [friction](friction.md) and accepted changes in their own design documents.

## Evidence and limits

The examples above were checked with the local compiler. The queue, timeout, identifier, streaming and
scalar examples were exercised in small programs. The [profile proposal](profile.md) includes a separate
check of the count using temporary generated C. The historical timings and throughput figures come from
the linked project measurements. This review did not repeat those benchmarks, run a complete suite or
ARM comparison, port a pass, or attempt a bootstrap. None of the proposed renames, language changes or
tools is part of the implementation as a result of this review.
