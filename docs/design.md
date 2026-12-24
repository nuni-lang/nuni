# elmx design

elmx compiles plain Elm to native C with Perceus reference counting, for running Elm on the
server. It is an experiment: compile the simple language natively and optimize it hard before
adding any language feature.

## Settled by the owner (2026-12-24)

- **The language is Elm's syntax and types.** No type classes, no `do`.
- **Compatibility with upstream Elm is not a goal:** not its core library's exact behaviour, its
  packages or its tools. Where native code has a simpler, faster or more correct answer, take it.
- **No Elm Architecture and no Elm runtime model.** No `Cmd`, `Sub`, `Program`, ports or
  `Process.spawn`. `main` is a task.
- **JavaScript's constraints are gone.** For example, strings are UTF-8.
- **`Task e a` means an async computation, and nothing else.** A function is a `Task` if and only
  if it is async. Effects are not tracked: reading the clock or randomness is an ordinary call.
- **The end goal is speed and memory use comparable to C, Rust and Zig,** and at worst to Go. Every
  optimization that pays is in scope.
- **The primitives must feel like Elm,** not foreign or injected.

It follows that an ordinary call can be impure. Such calls run exactly where they are written:
`let` definitions in source order, an unused one included. The optimizer may not merge, move or
drop a call that can reach an impure host function. It works that out itself; types don't show it.

## Proposed, open to critique

- `main : Task String ()`. A failure prints its `String` to stderr and exits with 1.
- `Int` is 64-bit and wraps; `Bitwise` works on all 64 bits. Division and remainder by zero give 0.
- One thread runs all Elm code, so counts are not atomic. I/O overlaps through an event loop.
  Blocking calls go to a small pool that never touches Elm values.

### Command-line programs

```elm
-- Env: copied once, before main starts
arguments        : List String
get              : String -> Maybe String
workingDirectory : String

-- Console
print      : String -> Task Console.Error ()
printError : String -> Task Console.Error ()
readLine   : Task Console.Error (Maybe String)      -- Nothing at the end of input

-- Process
exit  : Int -> a
sleep : Float -> Task x ()             -- milliseconds
run   : String -> List String -> Task Process.Error { exitCode : Int, stdout : String, stderr : String }

-- File
read, readBytes, write, writeBytes, append, list, info, makeDirectory, rename, remove

-- Time and Random
Time.now        : () -> Posix           -- () because a name without arguments is computed once
Time.elapsed    : () -> Float           -- monotonic
Random.generate : Generator a -> a
Crypto.Random.bytes : Int -> Bytes      -- cryptographically secure
```

### Streams

```elm
read        : Input -> Task Stream.Error (Maybe Bytes)
write       : Bytes -> Output -> Task Stream.Error ()
closeInput  : Input -> Task Stream.Error ()    -- closing twice is fine
closeOutput : Output -> Task Stream.Error ()   -- a failed flush is reported here

Console.stdin  : Input
Console.stdout : Output
File.openRead  : String -> Task File.Error Input
File.openWrite : String -> Task File.Error Output
```

### Servers

```elm
Tcp.listen  : { host : String, port_ : Int, limit : Int } -> (Connection -> Task Never ()) -> Task Tcp.Error ()
Tcp.connect : { host : String, port_ : Int } -> Task Tcp.Error Connection
-- Connection = { input : Input, output : Output }

Task.concurrent : List (Task x a) -> Task x (List a)
Task.race       : Task x a -> List (Task x a) -> Task x a      -- never an empty race
Task.finally    : Task Never () -> Task x a -> Task x a
Task.bracket    : Task x r -> (r -> Task Never ()) -> (r -> Task x a) -> Task x a
Task.defer      : (() -> Task x a) -> Task x a                 -- calls in it run when it starts
```

- A task is a description: running it twice does its work twice.
- `concurrent` keeps the order of its list. A failure cancels the others and waits for their
  cleanup. `race` takes the first to end, failed or not, cancels the rest and waits likewise.
- `finally` and `bracket` clean up exactly once, on success, failure or cancellation.
- `limit` is how many connections are handled at once: when full, the server stops accepting.
  A connection closes when its handler ends.
- A long computation must not starve other connections: the scheduler needs a way to switch
  inside one. Open.

HTTP, timeouts, argument parsing, logging and database drivers are written in Elm on top.
Shared state between requests is left out until a real server needs it.

### Handled by the runtime

- The first SIGINT or SIGTERM cancels `main` and runs its cleanups.
- A closed output pipe ends a program that writes to stdout quietly. A client that disconnects
  never ends a server.

### Text

A `String` is UTF-8, and `length`, `slice` and `indexes` count its `Char`s (Unicode scalar
values). Bytes that are not UTF-8 are an error when read as a `String`; a stream has an
incremental decoder, as a character can span two reads.

## Representation of records and tuples

Every function is compiled once per concrete type, so a record's fields are known. Today each
record is a heap object with a count. Measured by hand on `bench/programs/Records.elm`
(2026-12-24, best of 3): 0.57 s as now, 0.45 s updated in place when unshared, 0.16 s as a C
struct, 0.13 s for the same loop written in C.

- A small record or tuple is held as its fields: no object and no count of its own. A field that
  is a string, a list or another object is counted as before.
- A large one stays a heap object, updated in place when unshared. The limit is to be measured.
- An object's field that is a small record (a list's head, a constructor's argument) is stored in
  the object.
- A call to an unknown function passes one word per argument: a small record is split into words
  or put in an object there. Open.
