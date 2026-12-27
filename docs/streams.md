# Streams

All that comes or goes piece by piece is one of two types. `Stream x a` gives values `a`, one after the other, and may
fail with `x`. `Sink x a` takes them. Files, connections, standard input and output, programs, the rows of a query and
the bodies of HTTP are streams and sinks, so what works on one works on all.

```nuni
total : Task File.Error Int
total =
    File.stream (Path.from "sales.csv")
        |> Stream.lines
        |> Stream.filterMap amount
        |> Stream.fold (+) 0


backup : Task String ()
backup =
    File.stream (Path.from "access.log")
        |> Stream.mapError File.errorToString
        |> Process.pipe "gzip" [] Process.errorToString
        |> Stream.into (Sink.mapError File.errorToString (File.sink (Path.from "access.log.gz")))


fetchAll : List Url -> Task Error ()
fetchAll urls =
    Stream.fromList urls
        |> Stream.mapTask 8 fetch
        |> Stream.forEach save
```

The sources (`library/core/src/Stream.nuni`, `Sink.nuni`) document each function.

## What holds for all of them

- **A stream is a description**, as a task is. Running it (`fold`, `into`, `forEach`, `toList`, `first`) opens what it
  needs; running it twice does the work twice. What a connection, a request or standard input gives comes once: run
  again, the stream goes on after what was read, which may be more than the first run gave: `first` of `lines` has read a
  piece with many lines. For the first values and then the rest there is `splitAt`.
- **What it opens is closed once**, the latest first: at its end, when it fails, when it is cancelled, and when nobody
  wants more of it (`take`, `takeWhile`, `first`, `zip`). In `append` and `concatMap` one stream is closed before the
  next opens.
- **Nothing is read before it is asked for.** A slow taker slows down the source, and memory does not grow with the
  length. `buffer n` runs ahead by about `n` values; `mapTask n` has at most `n` tasks at once and gives their results in order;
  `merge` runs several streams beside each other.
- **A failure ends it.** `onError` goes on with another stream. A file fails with `File.Error` and a connection with
  `Stream.Error`, so between the two one side needs a `mapError`.
- `scan` is how to write a parser or a protocol: a state, and any number of values for each that comes.

## Rows

`Sqlite.stream` gives the rows of a query a few hundred at a time, for answers too large for a list. Each open stream has
a reader of its own and sees the database as it was when it began; others read and write meanwhile. At most 16 can be open
on one database, and one more fails at once instead of waiting. A database in memory and a transaction have none.
A million rows take 0.20 s, and 0.16 s with `Sqlite.query`, which keeps them all.

## HTTP

A request's `body` is a stream, which can be read once: a second reader gets nothing. `Http.readJson`, `readText` and `readBytes` take the `Size` they accept at most and fail with
the response to send, so a handler says what is too much; there is no limit for all requests any more.

```nuni
create : Request -> Task Never Response
create request =
    Http.readJson (Size.kilobytes 64) request
        |> Task.andThen save
        |> Task.map (\_ -> Http.status 201)
        |> Task.onError Task.succeed
```

A response's body is one too. If it is there already it is sent with its length; `Http.stream` sends one as it comes, in
chunks, `Http.file` a file, and `Http.events` live updates for a page (`EventSource`).

- A body the handler does not read is skipped if it is at most 256 KB; if it is longer, the connection is closed after the
  response. A client that waits for `100 Continue` is asked for the body when the handler first reads it.
- A response that fails after it has begun cannot say so with a status. The connection is closed before the body is
  complete, which clients report, and the reason is written to standard error.
- When a client closes its connection, the stream it was being sent is cancelled. That includes one that closes only
  its own side, as proxies and Go's server take it too.

## How it works

A stream is a task that gives a *step*: the end, or some values and the task for the next step. Values come in groups, a
`List` for each read, and `map` or `filter` work on a whole group in a loop without a call for each value. A group is
never held back to fill it, so a line typed at a terminal is there at once.

Resources belong to a *scope* (`runtime/src/streams.c`), which the function that runs the stream makes and unwinds. A part that ends
early, such as a file in `concatMap`, has a scope in it. A scope is not tied to a fiber, so a step may run in another, as in
`Task.timeout`. A stream that opens nothing, such as a request's body, is `Plain` and runs without a scope.

`buffer`, `merge` and `mapTask` run fibers in a group that lives until the scope closes. They hand values over through
what the group holds, with one latch for the taker and one for each maker.

A step can also say that all the bytes a descriptor still has come next. `into` a sink that is a descriptor too gives both to
the system (`runtime/src/transfer.c`: `copy_file_range`, `sendfile`, `splice`), which moves them without the program
touching them. Any function in between, or a pair the system does not support, takes the ordinary way.
