# Queues between tasks

A proposal of 2026-12-26; nothing of it is built. It is about what `programs/tally` ran into: hits collected in a `Cell` with
`List.push` made the server 25 times slower.

## Why it is slow

A cell's value is shared: whoever reads it keeps it while others change the cell. `List.push` can write in place only in a
list nobody else holds, so on a cell's list it copies all of it, each time. `::` shares the rest and copies nothing, but then
the last item is the first. The documentation of `Cell` says so, which has not helped: both programs with a queue in a cell
(`tally` and the test `Cells`) were written with `List.push`.

## The proposal: `Queue`

What tasks hand to each other, first in, first out, with a limit.

```elm
module Queue exposing (Queue, new, put, offer, take, takeAll)

new : Int -> Task x (Queue a)        -- for at most so many items

put : a -> Queue a -> Task x ()      -- waits while it is full
offer : a -> Queue a -> Task x Bool  -- does not wait: False if it is full

take : Queue a -> Task x a           -- waits while it is empty
takeAll : Queue a -> Task x (List a) -- all there are; waits while it is empty
```

In `tally`, where a hit comes in and once a second all are written:

```elm
Queue.offer hit service.waiting

do
    Task.sleep 1000
    hits <- Queue.takeAll queue
    Store.record hits database
```

A worker, of which any number may run:

```elm
work jobs =
    do
        job <- Queue.take jobs
        run job
        work jobs
```

- **It is no second list.** `List` stays the only type for a sequence of values. A `Queue` is, as a `Cell`, a place that tasks
  share: it cannot be compared, mapped or matched, and all that is done with it is a `Task`. What comes out is a `List`.
- **The limit is not optional.** A queue without one is how a server runs out of memory when what empties it is slow; the
  review of `tally` found just that. `put` slows down whoever fills it, `offer` lets a server answer 503.
- **Cancelling is as with `Cell.wait`:** a `take` that is cancelled has taken nothing, also in `Task.timeout` and with a
  `Task.map` after it.
- **Inside** it is a `Cell` of two lists: items go to the front of one, and it is reversed when the other is empty. About 60
  lines of nuni, and nothing in the runtime or the compiler.

## Measured

A prototype of it in a server: each request adds an item of three fields; 128 connections. "The most a cell can do" is a
counter, which has nothing to copy.

| Requests/s | 1 core | 12 cores |
|---|---|---|
| `List.push` in a `Cell` | 12,500 | 11,000 |
| `::` in a `Cell`, reversed when read | 123,000 | 575,000 |
| `Queue`, `takeAll` once a second | 119,000 | 550,000 |
| `Queue`, `take` one by one | 122,000 | 477,000 |
| the most a cell can do | 126,000 | 613,000 |
| no cell | 128,000 | 774,000 |

## The other way: a `Cell` that does not copy

While a change runs, the cell could give its value away, so that the change is its only holder and `List.push` writes in
place. Existing programs would become faster without a change. Against it:

- **It gains little beyond this.** With its queue right, `tally` at full load spends about 8 % of its time where cells copy.
- **It is not reliable.** One task that holds an older value, such as a page that reads the cell, and it copies again. The
  program would be fast in a test and slow in use.
- **It is a deep change.** Compiled code writes in place only what one thread owns. It would have to do so with objects of
  several threads, and remember each place it wrote to, so that what it put there can be given to all threads as well. A
  mistake there is memory that is wrong once in a million times.
- **A change could no longer be tried again.** Today others go on while one runs and it is repeated if they were first; it
  would have to lock the cell for as long as it takes.

It may still pay for a large `Dict` that changes all the time. No program has one yet.

## Left out

- `size` and `isEmpty`: the answer is old when it comes. A program that needs one can keep a `Cell` beside it.
- Closing a queue: whoever empties it is cancelled with the rest (`Task.race`). To be added when a program needs an end.
- `Queue.stream`: `Stream.unfold` on `take` is one line.

## Steps

1. `Queue` in the library, with tests on several cores: no item lost, none twice, order kept, cancelled takes and puts.
2. `tally` on it, measured again; its own limit and counter go away.
3. The documentation of `Cell` names `Queue` where it warns of lists.
