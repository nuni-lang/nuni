# Before the freeze

What is decided before the language and the library are only added to and made faster, and before the compiler is written in nuni. The owner gave
this task on 2026-12-27, to be decided without asking and checked with Codex. A line is here because it could not be changed later without
breaking programs. What can be added later is not a reason to wait.

**State**: ☐ to do, ◐ begun, ☑ done.

Codex (Astra 6.3) audited the whole library and the specification on its own on 2026-12-27; what it found and was confirmed is below, and what was decided
otherwise is at the end, with the reason.

## Rules that keep it stable

1. A module, a function or an instance may be added at any time. A name of the program comes before one of its packages, and that before one of the library;
   a name from an `import` that is written comes before one that every module gets by itself, and a module imported as `X` is all of `X`. The modules that every module gets (`Basics`, `Debug`, `List`, `Maybe`,
   `Result`, `String`, `Char`, `Tuple`, `Codec`) are those nine for good. Only who writes `exposing (..)` takes what comes: a new name can hide one that every module gets, and two such imports may have to name one of
   them later. A package that gains a module the library has too takes its place in who uses it, which is a new second number for that package.
2. A type that a program can take apart (`Type(..)`) gets no new constructors. Error types therefore have a case with a text where anything new goes, mostly `Failed`; those of formats have `Malformed`, `Mismatch` or `Damaged`.
3. A record that a function *takes* gets no new fields. What will need more later is a type of its own, made by a function and changed by others
   (`Http.Client.get url |> withTimeout …`, `Postgres.config … |> withConnections …`).
4. A record that a function *gives* may get fields. Who writes its name (`Http.Request -> …`) does not notice; who writes its fields out does.
5. A mistake of the program stops it: `Debug.todo`, a division by zero, a place outside of a list that is written to, a stack that is full. What can happen without a
   mistake is a `Maybe`, a `Result` or an error.
6. What is written to a file or a network keeps its form: the names in JSON, a `Path`, `Instant.toIso`.
7. A function given to a `Task` or a `Stream` is called when that runs, each time it runs, and never before.

## The language

| | What | Decision |
|---|---|---|
| ☑ | `x // 0`, `modBy 0`, `remainderBy 0` gave 0 | They stop the program. A wrong number that nobody notices is worse, and from stopping one can go back to something milder, but not the other way |
| ☑ | A `let` without parameters whose type is open ran once for each type it was used at, and with a class not at all if unused | It runs once, where it stands. If a class is needed, its type is what its uses say, one for all |
| ☑ | Evaluation was described "informatively" | Rules: the order, what runs once, when values of the top level are worked out |
| ☑ | NaN is not itself, and is greater than everything and less than nothing at once: a `Dict` loses it, a sort leaves its list unsorted | One order for `==`, `<`, `compare`, sorting and keys: NaN is itself and greater than all numbers, `0` and `-0` are the same. If that costs speed, see the perf log |
| ☑ | `9223372036854775808` was the smallest number, `0xFFFFFFFFFFFFFFFF` two expressions | A decimal number has to fit (one more for a negative one). A hexadecimal one is up to 64 bits, as written |
| ☑ | `'A'` and `'\u{0041}'` were two patterns; half characters of UTF-16 could be written | One pattern; a code from D800 to DFFF is an error |
| ☑ | A module that the library gains could make the one of a package ambiguous | Rule 1 |
| ☑ | `Int` past 64 bits; shifts by more than 63; `2 ^ -1` | Stay: it wraps, the shift counts modulo 64, and a negative power is 0 but for 1 and -1. Hashes and random numbers need the first, and checking costs time in every loop |
| ☑ | A local name may not be one of the module; no negative numbers in patterns; tuples of at most three | Stay: all can be allowed later. The numbers are since 2026-12-28, in the compiler in nuni (`patterns.md`) |

## The library

| | What | Decision |
|---|---|---|
| ☑ | `Task.forEach f [a, b]` called `f a` when it was made | Rule 7, there and wherever else it is broken |
| ☑ | `Task.bracket` made the task that gives back at once, `Stream.bracket` at the end | At the end, in both |
| ☑ | `Task.bracket` cannot be cancelled while it waits for what it takes | It can while it still waits for the first thing, as nothing is taken yet |
| ☑ | Standard input that cannot be read looked like its end | It stops the program, as output that cannot be written does |
| ☑ | `File.list` gave names as text, with `�` for what is none, so another file or none was meant | `List Path`, as `File.watch` gives, and a `Path` keeps the bytes of the system |
| ☑ | `Queue` sounds like a collection, and is a channel between tasks | `Channel`: `new`, `send`, `trySend`, `receive`, `receiveAll` |
| ☑ | `Sqlite` has decoders and lists of values, `postgres` has records | The same functions as in `postgres`. `Sqlite.Decode` and `Sqlite.Encode` go |
| ☑ | `Codec` writes `Bytes` as base64 before the format can say how | `writeBytes` and `readBytes` in `Writer` and `Reader`, which are base64 if a format does not say otherwise |
| ☑ | A `Json.Encode.Value` cannot be looked into; `Toml.Value` and `Yaml.Value` can | A module `Json.Value` with the type and its constructors, as they have |
| ☑ | `Http.serve`, `Tcp.listen` take records, which cannot get a field, as HTTPS and time limits will need | `Http.config { host, port } \|> Http.withLimit n`, and the same for `Tcp`, whose sockets that are files are `Tcp.configAt path` |
| ☑ | `Tcp.Connection` is a record of two streams, but `finish` and `Tls.secure` need the real ones | A type of its own, with `Tcp.input` and `Tcp.output`; `Udp.Socket` likewise |
| ☑ | `List.set` and `List.update` outside of the list do nothing | They stop the program (rule 5), if that costs nothing |
| ☑ | A negative place counts from the end in `String.slice`, and is 0 in `Bytes.slice` | It is 0 in both: counting from the end hides a mistake, and `right` and `dropRight` are there |
| ☑ | `String.lines "a\n"` is `[ "a", "" ]`, `Stream.lines` gives `"a"`; the one takes `\r` alone for an end, the other only sometimes | Lines end with `\n` or `\r\n`, in both, and there is none after the last end |
| ☑ | `String.words ""` is `[ "" ]` | `[]` |
| ☑ | `String.toFloat "1e400"` is `Just Infinity`, and JSON refuses it | `Nothing` |
| ☑ | `Archive.tar` filled a file that is shorter than it was said to be with zeros, and cut one that is longer | It fails, so it takes a function for its error, as `readTar` does |
| ☑ | A `Date` goes to the year 999999, an `Instant` to about 287000, so `Zone.find` gave a wrong day for the rest | A `Date` ends where an `Instant` does, but for one more day that another zone may need |
| ☑ | `Json.reader` does not check that a place is in the array | It does |
| ☑ | `Bitwise.shiftRightZfBy` | `shiftRightLogicalBy` |
| ☑ | `True` was declared before `False`, and `Just` before `Nothing`: an order of them would have been the wrong way round | `False < True` and `Nothing < Just x`, and both have `Ord` |

## Known mistakes and awkward places

| | What | Decision |
|---|---|---|
| ☑ | A program that stops does not say in which function | It names up to eight, the innermost first |
| ☑ | `nuni build` does not say where the program is, `nuni test` not that it builds | They do |
| ☑ | `nuni remove shout` does not suggest `me/shout`; `Env.args` not `Env.arguments`; `tick class at = …` not that `class` is a word of the language | They do |
| ☑ | Unused imports are not reported | `nuni check` says so, and `--fix` removes them |
| ☑ | Missing: `Ord Bool`, `List.unique`, `List.groupBy`, `List.dropLast`, `Result` and `Maybe` over a list | Added; `groupBy` is in `Dict`, which it gives, and the last are `Maybe.sequence` and `Result.sequence`, as `Task` has it |
| ☑ | TOML left out what is `null` in a list; YAML and TOML found the place of an error by taking its text apart | `Toml.encode` gives a `Result`, and says where it is; the place comes from `Codec.problemParts` |
| ☑ | The documents say that the types refuse a cell in its own value, and that functions can be compared | They say what is so |

| ☑ | A connection whose other side is gone without a word stayed open for ever | The system asks after 30 seconds without a word, and the connection fails about a minute after |
| ☑ | `File.info` follows links, so a walk through directories may go round for ever | It still does, and `File.Kind` stays as it is; `File.readLink` says whether a path is a link |
| ☑ | `Archive.fromDisk` gave another error than what it is used with; `Archive.zip` could not say that a name is too long | Both have `Archive.Error`, and `zip` takes a function for it, as `tar` does |
| ☑ | `Zone.Error` and `Compress.Error` had no case for what comes later | `Failed String` in both (rule 2) |
| ☑ | `Sqlite.Error` did not say which rule was broken, but in words | `code` has SQLite's name, as `SQLITE_CONSTRAINT_UNIQUE` |
| ☑ | A row of SQLite was read by what was in it: the same type could mean a column with JSON or several columns | The type alone decides: a record is columns by their names, a list or tuple columns in order, all else the only column |
| ☑ | A `Json.Value` from a row was an object of the columns or the only column, by what was in it; a `Dict` was never the only one | Both are the only column, also in `postgres`. Several columns are an error, which can become something later. `Reader` has `oneValue` for it |
| ☑ | A `Path` that is not UTF-8 was the text `[255]` in a column, which is the name of another file | It is a `blob` in SQLite, raw in Redis, and refused by a `text` of PostgreSQL. `Writer` has `writeRawString` for it |
| ☑ | The last moment there is was a day early in a zone east of Greenwich | A `Date` goes one day further than an `Instant`, in both directions |
| ☑ | A top-level value that only an unused function of open type names was not worked out | It is, as the specification says |
| ☑ | `File.streamFrom` took numbers | `Size`, as everywhere else |
| ☑ | `Char.toUpper 'ß'` was `S` | A character whose other case is several stays; `String.toUpper` has them all |

## Looked at, and left as it is

- **Records that the library gives** (`Http.Request`, `File.Info`) stay records and are not hidden behind functions, as Codex would have it: `request.path` is worth more
  than the freedom to add a field without anyone noticing who has written the type out.
- **`round`, `floor`, `ceiling` and `truncate` give an `Int`**, not a `Maybe Int`: 0 for NaN, and the largest or smallest `Int` for what is beyond. Rust's `as` does the same. Every
  use would have to deal with a `Nothing` that never comes.
- **`Json.encode` cannot fail.** NaN and the infinities are `null`, as in JavaScript. `Just Nothing` is `null` and comes back as `Nothing`, as in Rust's serde.
- **A number that does not fit an `Int` is a `Float` in `Json.Value`.** A decoder for all its digits can be added.
- **`Path.from` stays**: any text is a path, so it is no `fromString`, which may fail.
- **`Dict` asks for `Ord`**: a type whose order is written by hand needs it, and asking for less later breaks nothing.
- **Cells may call their function again**, and what a task took before it was cancelled stays taken. The documentation says so.

## Not now, and why it can wait

`nuni profile` ([proposal](profile.md)), HTTPS in the server, files in forms, `websocket`, `uuid`, `log`: all are additions.
