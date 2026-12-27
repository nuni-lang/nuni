# nuni design

nuni has Elm's syntax and types, with type classes and `do` added, and compiles to native C with Perceus reference
counting, for programs on servers.

## Settled by the owner (2026-12-24)

- **The language has Elm's syntax and types, with [type classes](classes.md) and [`do`](do.md).**
  A keyword is one only where the grammar has it.
- **Compatibility with upstream Elm is not a goal:** not its core library's exact behaviour, its
  packages or its tools. Where native code has a simpler, faster or more correct answer, take it.
- **`main` is a task.** There is no architecture to fit a program in.
- **JavaScript's constraints are gone.** For example, strings are UTF-8.
- **`Task e a` means an async computation, and nothing else.** A function is a `Task` if and only
  if it is async. Effects are not tracked: reading the clock or randomness is an ordinary call.
- **The end goal is speed and memory use comparable to C, Rust and Zig,** and at worst to Go. Every
  optimization that pays is in scope.
- **The primitives must feel like the rest of the language,** not foreign or injected.
- **No error unions** (2026-12-27), that is, no `Task (File.Error | Json.Error) a` whose cases the compiler collects by itself. A program names
  its errors in a `type` and says `Task.mapError NoConfig` at each step. That tells which step failed, where a union of two `File.Error` could not;
  they were hardly missed in the programs we counted ([friction](friction.md)), and they would be a second kind of type. If the `mapError` becomes too much, a function of
  the library comes before new syntax. Not measured: a large service with files, a network and a database at once.

It follows that an ordinary call can be impure. Such calls run exactly where they are written:
`let` definitions in source order, an unused one included. The optimizer may not merge, move or
drop a call that can reach an impure host function. It works that out itself; types don't show it.

## The library for servers

- `main` is a `Task String ()`, or a `String` to print. A failure prints its `String` to stderr and
  exits with 1.
- `Int` is 64-bit and wraps; `Bitwise` works on all 64 bits. Division and remainder by zero stop the program: a
  0 would be a wrong number that nobody notices.
- A value belongs to one thread, so counts are not atomic. A program has one that runs the program, and a
  server more (see *Servers*). I/O overlaps through each one's event loop.
  Blocking calls (files, names, processes) go to a small pool that never touches its values.

The modules are `Task`, `Console`, `Env`, `File`, `Process`, `Stream`, `Sink`, `Tcp`, `Http`, `Bytes`, `Time` and
`Random`; their sources in `library/core/src` document each function. What is async is a `Task`
(`File.read`, `Console.readLine`, `Tcp.connect`); what is not is a value or a call (`Env.get`,
`Instant.now ()`, `Random.int 1 6`, `Process.exit 2`). `Instant.now` takes `()` because a name without
arguments is computed once.

A `Task` is itself plain nuni, in the hidden module `Host`: a function of what to do with its value and
with its error. The runtime (`runtime/src/host.c`) keeps the fibers, timers, descriptors and pool.

### Tasks

- A task is a description: running it twice does its work twice.
- `concurrent` keeps the order of its list. A failure cancels the others and waits for their
  cleanup. `race` takes the first to end, failed or not, cancels the rest and waits likewise.
  In `timeout` the first completion processed by the event loop wins. A timer that wins cancels
  the task and gives `Nothing` after cleanup. A completed `Cell.wait` wins through any number of
  directly enclosing timeouts, even against ready timers. Cancellation during additional work
  inside the timeout (including cleanup) does not undo an earlier change.
- `finally` and `bracket` clean up exactly once, on success, failure or cancellation.
- What is opened is closed: `Tcp.connect`, `Process.start` and `Sink.open` take what to do with
  the connection, program or sink, and a stream closes what it opened ([streams](streams.md)).
- A top-level task may refer to itself, so a loop is `loop = step |> Task.andThen (\_ -> loop)`.
- A long computation starves the other tasks of its thread until it ends, unless it is one of `Task.compute`, which
  runs on another ([parallel](parallel.md)). A cancelled one runs to its end, and nobody waits for it.
- Recursive top-level values are computed once per concrete type, like other globals. Within a
  recursive group, reading a value early initializes it then. Demanding its own unfinished result
  traps as a stack overflow. Use `Task.defer` to repeat a call each time the task runs.

### Servers

- `Tcp.withLimit` and `Http.withLimit` say how many connections are handled at once, 1000 if nothing is said: when full, the
  server stops accepting. A connection closes when its handler ends.
- A server uses every core the process may (its affinity and its cgroup's `cpu.max`; `NUNI_CORES` sets
  another number). The first thread accepts and gives each connection to the core with the fewest, where it
  stays. Cores start as connections come.
- Cores share nothing that changes (`runtime/src/cores.c`). Each has a heap of its own and a copy of the
  handler with what it captures; top-level values are read by all, and lose their counts for good before
  the first core starts. A handler may write to a sink kept open around the server (`Sink.open`), and
  should not read standard input.
- Each core gives back most of its empty pages before it sleeps, since no other thread can. A file is closed by
  the thread that opened it alone. A process that may open few files or map little gets fewer cores.
- A connection that several cores use, such as one to a database, tells a core of what comes only while that core waits for it. One that a single
  core uses is asked for once.
- `Http` is written in nuni on `Tcp`: HTTP/1.1, connections kept open, and bodies
  that are [streams](streams.md) both ways. A request whose
  length is ambiguous is refused.
- Tasks share state in a `Cell` (`library/core/src/Cell.nuni`, `runtime/src/cells.c`): `new`, `read`, `update` with a
  pure function, and `wait`, which waits until its function allows the change. This is nuni's design, but for two
  things. A cell's value lives outside the cores' heaps, in memory any thread may free, and has negative counts,
  changed atomically; a change copies there only what is new in the value. And nothing stops a cell from being in its
  own value, by a type that holds a cell of itself or by a function: that one is never freed.
- A change is tried without a lock, and again if another came first; after four times the others wait for it.
- JSON is read and written as nuni/json does it (`library/core/src/Json/`), with `required` and `optional` for the
  fields of a record. A text is read once in C, with SIMD (`runtime/src/json.c`), into a flat index of its values, 8 bytes
  each, which the decoders walk; strings that are long become views of the text. Refused are a name twice in an object,
  a number no `Float` holds, and for `int` one no `Int` holds: nothing is rounded or lost in silence.
- `Json.encode` and `Json.decode` work on types, through the classes `Encode` and `Decode` of `Codec`, which any format
  can implement (see [type classes](classes.md)). They push the text and walk the index as the encoders and decoders
  do, but nothing stands between: 0.68 times the time to write a list of records, and 0.60 to read it.
- A call of a kernel function whose types are not all written is refused (`mono.rs`, `fits`): what it gave used to be
  taken for whatever its variable defaults to.
- The drivers of databases that are servers are left out.
- SQLite is part of the runtime (`runtime/vendor/sqlite`, `runtime/src/sqlite.c`), linked only into a program that uses
  `Sqlite`; it is compiled once and kept in `~/.cache/nuni`. A database has a thread that writes and up to eight that
  read, each with its connection, so no core waits for the disk. Writes that come while the disk is busy share the next
  commit, which is synced before any of them is answered; if it cannot be kept as a whole, or one of them leaves a
  deferred foreign key open, each runs again on its own, so an answer is what it would have been alone. A transaction of
  the program has the writer to itself; one in another is a savepoint. Values are named (`:id`) and never part of the
  text. A row is a record, or a tuple by the place of its columns, as in the package `postgres`.
- `Http.serve` told to stop, by SIGTERM or SIGINT, takes no more connections, closes those that are idle, answers the
  requests that have begun, for at most 8 seconds, and is then cancelled with the rest of the program, which exits with
  0. `Tcp.listen` does not know what is idle, so it is cancelled at once, and the program exits with 0 too: a server ends
  no other way, and what watches over services takes anything but 0 or the signal itself for a failure. A program that
  is no server was interrupted, and ends by the signal, as shells expect.

### Handled by the runtime

- The first SIGINT or SIGTERM cancels `main`, once its HTTP servers have ended what they had begun, and runs its
  cleanups; a second one ends the program.
- Standard output is written when the program waits, ends or has much to write, and at once to a
  terminal. If it cannot be written the program ends, quietly if its reader has gone, so `Console.print`
  never fails. A client that disconnects never ends a server.

### Text

A `String` is UTF-8, and `length`, `slice` and `indexes` count its `Char`s (Unicode scalar
values). `File.read` fails for bytes that are not UTF-8; a stream gives `Bytes`, as a character can
span two reads: `Stream.lines` and `Stream.text` make strings of them.

## Tools

All are commands of `nuni`; `nuni help` says what each does.

- A build is for development unless `--release` is given. It has the same passes over the whole program, then makes a C
  file of each module (`crates/nuni_c/src/parts.rs`), in which names stay the same after an edit elsewhere. Objects are
  kept by their content in `.nuni/objects`, for a day after their last use, and the runtime, compiled apart, in
  `~/.cache/nuni`. A release is one C file with the runtime in it, so the C compiler sees all.
- The suite runs each program both ways, and with sanitizers.
- An error says in plain words what is wrong at the place that is wrong, and offers a change where it knows one
  (`Diagnostic::fixes`). `check --fix` applies those that stand alone, checks again and keeps what leaves fewer errors.
  `docs/errors.md` has a page for each kind; a test checks its examples.
- Tests and benchmarks are written with a package built into the compiler (`library/test`), which only modules in
  `tests/` and `benchmarks/` see. The command writes a module that lists what they expose and runs it. A test that ends the
  program fails, and the program is started again after it.
- `nuni lsp` (`crates/nuni/src/lsp.rs`) checks the whole project after each edit and keeps nothing between two: that
  takes less time than typing the next letter. It writes nothing into a project.
- `format` has one style and no settings (`docs/spec/09-formatting.md`), and refuses to write a file that would not read as
  the same program with the same comments.
- `doc` reads the comments in sources; there is no site yet.

## Packages

`nuni help` (PROJECTS) says what `nuni.toml` and `nuni.lock` hold. `crates/nuni_project` reads them.

- A package is a git repository or a directory; there is no registry. Versions are tags.
- One version of a package is in a program, so its types are the same everywhere. It is the highest anyone asks for, and
  not the newest there is: nothing is searched for, and a new release changes nothing until somebody asks for it
  (`resolve.rs`). Go chooses the same way.
- Versions work alike if the first number that is not 0 is the same: 1.2.0 and 1.3.0, but not 0.1.0 and 0.2.0, as with Cargo.
- `nuni = "0.1.0-alpha.3"` in `nuni.toml` is the first nuni a project works with. It is looked at before everything else in
  the file, so that a key of a later nuni is not what an earlier one complains about. There is no last one: nobody
  knows what a later nuni will break. `add` and `update` go back to the newest version of a package that fits.
- A lock holds the commit and a hash of `nuni.toml` and `src/`. The hash is checked each time: a
  damaged copy in the cache is fetched again.
- git runs without hooks, and links in a repository become plain files. A package has no scripts and no C.
- The language server never uses the network. It shows the errors of packages in directories too.

## Representation of records and tuples

Every function is compiled once per concrete type, so a record's fields are known. Today each
record is a heap object with a count. Measured by hand on `bench/programs/Records.nuni`
(2026-12-24, best of 3): 0.57 s as now, 0.45 s updated in place when unshared, 0.16 s as a C
struct, 0.13 s for the same loop written in C.

- A small record or tuple is held as its fields: no object and no count of its own. A field that
  is a string, a list or another object is counted as before.
- A large one stays a heap object, updated in place when unshared. The limit is to be measured.
- An object's field that is a small record (a list's head, a constructor's argument) is stored in
  the object.
- A call to an unknown function passes one word per argument: a small record is split into words
  or put in an object there. Open.

## What always holds

Comments, tests and messages name these. The suite checks them, and a build with debug assertions checks those of the
back end after every pass.

| | |
|---|---|
| I1, I2, I3 | Tokens cover a file without gaps; a tree prints as the bytes it was read from; a tree is well formed |
| I5 | Nesting, the depth of types and the work done are bounded: past a bound there is a `limit` diagnostic, never an overflow |
| I6 | What is wrong is reported once: its type is the poison type, which agrees with anything |
| I7 | The types inferred pass a small checker of their own (`nuni_recheck`) |
| I8, I12 | What nuni prints depends neither on the number of threads nor on how names are numbered |
| B-I1, B-I2 | Core is well typed; after monomorphization no type has a variable |
| B-I3 | Low is well formed: variables are bound, layouts agree, jumps are in scope |
| B-I4 | The interpreters of Core and Low and the compiled program give the same output |
| B-I5 | The interpreters keep stacks of their own, so a deep program cannot overflow the compiler's |
| B-I6, B-I7 | Each reference is given away or dropped once and not read after that; a program ends with an empty heap |
