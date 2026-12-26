# Friction

What writing real programs in nuni showed. One line per annoyance: what was written, what
happened, how often, and what came of it. A new language feature needs two entries from real
programs and a library attempt that fell short; a missing function,
a poor message or a bug needs one. Whoever writes the program adds the line, the owner's by hand.

The entries up to 2026-12-24 are about the nuni of before, which had `do`, needs, error lists and an `Array`. They are kept
for what they say about the language; "done" there does not mean done here.

## Trial programs, 2026-12-23
A site generator (236 lines), a grep (57) and a two-database program (51), all with fake hosts,
written by Claude to test the direction. They count as a trial, not as real uses.

| What happened | Times | What comes of it |
|---|---|---|
| `[ … ]` builds an `Array`, which has no `filter`, `sort` or `find`: converted to `List` and back | 7 | done: `Array` has them |
| A closed error list stored in a record's function does not join a bigger one; three errors at first writing, then an adapter function per case | 3 | done: the list is left open on the record (`Files e`), and the message says so. Reopened if a second real program needs one list handled exactly on a record it is given (`research/error-widening.md`) |
| `total = foldl (…) 0` fails: "`Foldable a` is ambiguous" | 1 | done: the message says to add the parameter |
| No way to run a task per element; wrote `each` by hand | 1 | done: `forEach` |
| A trap prints `division-by-zero` with no source position | 1 | done: `at Main:5:7` |
| `length` is only `Array.length` or `List.length`, unlike `map` and `foldl` | 1 | watch |
| `\(1 == 1)`: "`Bool` has no `Display` instance", with no hint to use `show` | 1 | done |
| `"a" + b`: "`String` has no `Additive` instance", with no hint to use `++` | 1 | done |
| `[ 1 ] \|> List.filter f`: found `List a`, expected `Array a`, with no hint | 1 | done, both ways |
| `name = "x"` in a `do` block without `let`: "I got stuck here" | 1 | done |
| Building 236 lines takes 1.8 s, checking them 0.03 s | – | in part: 1.0 s, compiled at `-O1` by default |
| `if … then pure () else …` to skip an action | 1 | watch; `when` at a second real use |
| Two functions that call each other share one exact error list, annotated or not; the message points at a third function | 1 | watch; split so only one recurses |

What did not hurt: inferred needs and errors, two databases as two arguments, fakes as records,
`Task.using`, `Task.all`. Of the site generator's 27 functions, 2 take `files` and none only
passes it on.

## grep, 2026-12-23
`programs/grep`, the first program on the real host (194 lines, written by Claude; its options are
the owner's to write).

| What happened | Times | What comes of it |
|---|---|---|
| `if … then pure () else …` to skip a write | 1 | watch: the first real use of `when` |
| `pattern stdout stderr files` passed through three functions | 3 | bearable at this size; watch |
| A failed write to standard output looks like an unreadable file, `Failed` both, so the first version went on searching | 1 | watch: `orStop` at the write |
| `stdout \|> Sink.writeLine <\| long text` cannot be written, so a long text needs a `let` first | 100 test programs | watch |

## A newcomer's four tools, 2026-12-23
The acceptance trial of 5c: a line counter, a lister, a filter and a length checker, and grep's
options, written by an agent from the public documents alone.

| What happened | Times | What comes of it |
|---|---|---|
| A mistake inside `main` was reported at line 1, with a false second error | 3 | done: at the mistake, once |
| `nuni run` could not pass arguments | 1 | done: `-- ARGS` |
| No list of what the library offers; `String.toLower`, `map` over a string's characters, `Path.name` guessed | 6 | `Path.name` in 6; the rest waits for `-i` in grep |
| `print "hi"` and `main = pure ()` get no hint of `stdout` and `main _ =` | 2 | `print`: done; `main = pure ()`: watch |
| `Exit 1`'s number is a `Byte`: an `Int` or `-1` there gets no hint | 2 | done for an `Int`; `-1`: watch |
| One `Task.andThen` gave two "ambiguous" errors before the useful one | 1 | watch |
| Every single-file program is built as `.nuni/Main`, one over the other, in the current directory | 1 | done: the cache directory |

## The site generator, 2026-12-23
`programs/site`, first version, written by Claude; the layout is the owner's to write. It worked on
the first run after it type-checked, and found three dead links in `docs/`.

| What happened | Times | What comes of it |
|---|---|---|
| `String.fromList` took an `Array` | 4 | done: `fromArray`, in `Dict` and `Set` too |
| `::` patterns need a `List` and every text function gives an `Array`: `List.fromArray` and `List.toArray` all over the Markdown parser | 15 | watch: the next parser decides |
| A small helper named `after`, `text` or `inside` clashes with every local of that name, all reported at the local | 25 | watch; the error could be reported once, at the helper |
| `links = Array.concatMap (…)` cannot call itself: "only functions can"; nothing says to add the parameter | 3 | done |

## The first tests, 2026-12-23
`programs/site/tests`, and the test library itself, written by Claude.

| What happened | Times | What comes of it |
|---|---|---|
| A long failed value on one line hid which part was wrong | 1 | done: a line for each part, and only the ones that differ |
| A parameter named as a function further down (`above`) is an error at the parameter | 1 | watch, with the site generator's |
| `Maybe.withDefault -1` is a subtraction, reported as a missing `Additive` instance of a function | 1 | done: the message says to write `(-1)` |
| `Block` could not be compared until it derived `Eq` and `Show` | 1 | none: said by the error |
| The directory of a path was written by hand in the site generator and in the test library | 2 | `Path.parent`, with the next program that needs it |

## A newcomer's link checker, 2026-12-23
The acceptance trial of 6: `links DIRECTORY`, its tests, a script and an unplanned feature, written
by an agent from the public documents alone.

| What happened | Times | What comes of it |
|---|---|---|
| An interrupted `nuni test` or `nuni run` left a looping program running | 1 | done: `run` becomes the program, and a tested one ends with `nuni test` |
| A `#!` line did not parse, and its program could take no arguments | 1 | done |
| `format` put a comment at the end of a line on the next element | 1 | done |
| `!=`, `Exit`, `NotFound`, and `\(problem)` of an error union: the error did not say what to write | 4 | done |
| A failed program test did not show the program's standard error | 1 | done |
| `nuni check` refused a script | 1 | done |
| `Just a when ok ->` does not say that a guard is `if`; `[ a, .. ]` does not say there is no such pattern | 2 | done |
| A failure among several in `all` does not say which one it was | 1 | watch |
| `Char` classes are ASCII only, so a heading's anchor lost its `Á` | 1 | watch: the site generator has the same need |
| No list of what the library offers | 2 | done: `site library/core/src OUT` |

## The service, 2026-12-24
`library/std` and `library/test`, written by Claude for milestone 7.

| What happened | Times | What comes of it |
|---|---|---|
| A task written as `Task [] a` joins no other; written `Task e a` it joins all | 2 | done: the message says so; the library and the examples write `e` |
| A helper named `first`, `items`, `fields`, `line` or `end` clashes with every local of that name in the module | 8 | the third program to say so: decide in the review |
| `Array.slice` was private, and a parser needs it | 2 | done |
| Parsing loops cannot use `do`: a step inside `andThen` is not a tail call, so 100,000 items would take the stack; they are written with `case` | 3 | watch, with proper tail calls |
| `replace "&" "&amp;"` and the rest of HTML's escaping written in `programs/site` and again in `programs/links` | 2 | propose: `Html.escape` in std, with the owner |
| Reading a row needs a function that answers `Nothing` for a row that cannot come | 2 | watch, with the third table |
| `forEach` of a query needs `map (\_ -> ())`; a `do` statement that gives a value needs `_ <-` | 4 | watch: the rule catches real mistakes too |
| The tests of the service, a database and all, needed nothing but `task` and `Sqlite.withMemory` | 3 | none |

## A newcomer's service, 2026-12-24
The acceptance trial of 7: `notes`, a service with its tests and a background task, written by an agent from
the public documents alone. One compile error in all.

| What happened | Times | What comes of it |
|---|---|---|
| A function that does not handle every case of an error is told "a union is never widened" | 2 | done: it names the missing cases |
| A time limit around a query never passes under `nuni test` | 1 | the clock cannot guess how long a query takes; said in the guide |
| One slow query holds back the others on its database | 1 | said in the guide; more connections when a program needs them |
| 300 idle connections held the server for 30 seconds | 1 | done: 1,000 connections, and 10 seconds to begin a request |
| The type of a handler that is given a task for the time is hard to write | 1 | watch; the guide says what to write |
| A block without `do` says "this does not continue the declaration" | 1 | watch |
| `foldM` in `Result` over 250,000 items took a stack frame each and stopped a server with little memory | 1 | done in `Json`; the cause is proper tail calls, for the review |
| ASCII lower case of a `String` written by hand | 3 | propose: `String.toAsciiLower`, beside `Char`'s |
| A text cut at the first separator, or at the first character that is not wanted | 5 | propose: one function for it, with the owner |
| No complete example of a service | 1 | done: `docs/guide/service.md` |

## The move to today's nuni, 2026-12-25
`programs/grep` (117 lines, was 194) and `programs/site` (1,750 with its tests), written again without `do`, needs or
error lists, by Claude. Both worked on their first run after they type-checked.

| What happened | Times | What comes of it |
|---|---|---|
| `List` has no `takeWhile` and `dropWhile`: written by hand in `Markdown`, used in `Reference` too | 18 calls | done: they are in `List` |
| No `List.last`: `List.reverse >> List.head` | 2 | done: `List.last` |
| No `List.find`: `List.filter >> List.head` | 1 | watch |
| A parameter may not have the name of a top-level function (`search`), so one of them needs a worse name | 1 | watch: it is Elm's rule |
| `Task.andThen (\_ -> …)` where the first result is of no use | 3 | done: [`do`](do.md) |
| Text put together with `++` instead of `\(…)` in a string | 45 lines | watch |
| `File.info` follows links, so a program that walks directories goes round in a loop of links until the system stops it | 2 programs | to decide: a kind for links |
| No reading with a check for UTF-8 line by line: `Stream.lines` puts `�` for what is not text | 1 | watch |
| Standard output that cannot be written ends the program with status 1, which for `grep` says "no match" | 1 | watch |
| Links in the library's comments are Elm's, `Basics#++`: `nuni doc` knows them, `programs/site` does not | 9 links | to do when the library is on the site |

What did not hurt: errors as `File.Error`, which one `Task.mapError` or `onError` handles; no fakes needed, as the logic of
`site` is in a module without tasks and its 11 tests call it directly; `List.parallelMap` took one word.

## The front end in nuni, 2026-12-25
`programs/compiler`: the lexer, the parser and the dumps, 3,150 lines without tables, by Claude. The same output as the Rust
one, problems included, for all 3,081 files of the repository, and for the same files damaged at random.

| What happened | Times | What comes of it |
|---|---|---|
| `{ r \| items = List.push x r.items }` copied the list on every push: `r` still held it. Nothing in the program says so | everywhere | done: fields are read before what changes them |
| Looking at the old state after the new one was made keeps the old one alive, and the next change copies. `mark parser` had to be taken before the rule ran | 4 | done for functions that only look; elsewhere still to know |
| State passed by hand as the last argument, `\|> rule` after `\|> rule` | all rules | none: it reads well, as a rule is `Parser -> Parser` |
| `andThen`, `Result` or `Maybe` chains in the lexer and the parser | 0 | `do` and error unions have nothing to do here: a parser that recovers never fails |
| Record updates that give one of 24 fields wrote all of them | all rules | done: what stays is not written |
| `case` on many operators and keywords as strings makes a string for each name | 1 | watch: a `case` on a slice of `Bytes` |

What did not hurt: `List.parallelMap` over the files was one word; most rules were right the first time they type-checked.

## Names and types in nuni, 2026-12-25
`programs/compiler`: names resolved and types inferred for programs without mistakes, 5,000 lines more, by Claude. The types of
all 118,000 expressions are the Rust ones, in the 1,697 programs of the repository without a problem, the projects and the
library modules those reach.

| What happened | Times | What comes of it |
|---|---|---|
| `andThen` with a function that names what was found, one deeper for each name | 62 in 2,069 lines of `Infer/` | done: [`do`](do.md), though not in `Infer/` yet, where it costs 7 % |
| `Done a state -> next a state` held `state` twice while `next` ran, so each `List.set` copied the list | the whole program: 20 % of its time | done in the compiler (`perceus.rs`) |
| A record's alias also makes a constructor, which cannot be exposed next to a variant of the same name | 9 names | watch: other names, or the module's name before them |
| No `traverse` or `sequence` for `Result`: `Try.each`, 20 lines | 36 uses | to decide: in `Result` |
| Two kinds of problems, one per part, made one type by hand (`Program.What`) with `Result.mapError` | 2 | error unions would save the type and 2 lines |
| `class` and `instance` are keywords: `className`, `instantiate` | 3 names | done: the words of declarations are names wherever no declaration is, and those of expressions are fields (`{ type = 1, if = 2 }`) |
| `let` computes all it names, also what only one branch needs: where that calls itself, the time was exponential | 2 | watch: a function instead |
| A type is a tree: one 2^30 long written out (`tests/run/doubling`), which the Rust one keeps once, does not end | 1 program | none: it is a test for that |

### The same with `do`
`Infer/Unify.nuni` as it is, and with the `do` of the earlier nuni: `p <- step`, a step without a name, `let`, and a last step.

```elm
records token a b =
    flat a
        |> andThen
            (\( members, rest ) ->
                flat b
                    |> andThen
                        (\( others, otherRest ) ->
                            let
                                onlyHere =
                                    List.filter (\member -> not (has member.name others)) members

                                onlyThere =
                                    List.filter (\member -> not (has member.name members)) others
                            in
                            put a (Linked b)
                                |> then_ (every (sameField token others) members)
                                |> then_ (rests token ( onlyHere, rest ) ( onlyThere, otherRest ))
                                |> andThen (\end -> put b (RecordOf (List.sortBy .name (others ++ onlyHere)) end))
                        )
            )
```

```elm
records token a b =
    do
        ( members, rest ) <- flat a
        ( others, otherRest ) <- flat b
        let
            onlyHere =
                List.filter (\member -> not (has member.name others)) members

            onlyThere =
                List.filter (\member -> not (has member.name members)) others
        put a (Linked b)
        every (sameField token others) members
        end <- rests token ( onlyHere, rest ) ( onlyThere, otherRest )
        put b (RecordOf (List.sortBy .name (others ++ onlyHere)) end)
```

20 lines become 14, and the deepest starts at column 16 instead of 36. A chain that passes one result on reads as well without it, as
`generalize` in `Infer/Expression.nuni` does. `do` needs a class for what has an `andThen`, over types that take a type
(`Task x`, `Result x`, `Infer`), and `Infer` as a type of its own, as an alias of a function cannot have an instance.
It was built after this; what it gave is in [do](do.md).

What this says: the lexer, the parser and the names had no use for `do` (10 such functions in 1,700 lines); the types, whose
every step can change what is known, did. Error unions saved next to nothing here: a compiler has few kinds of failure, each
from one place. Programs that use files, the network and a database at once are where to look for them.

### The messages

Every error of the Rust front end, with its explanation and fixes, in 60 modules and 19,800 lines (1,850 of them tables of
Unicode). Codex wrote the checks of names and of patterns, Claude those of types and kinds.

| What happened | Times | What comes of it |
|---|---|---|
| Two modules have a constructor of one name (`Function` of a type and of a place, `Union` of a name and of a declaration), and importing both with `(..)` makes every use ambiguous | 4 | renamed or qualified; watch |
| A helper's or a local's name is taken by a function of the module (`first`, `one`, `after`, `known`, `span`): the shadowing rule wants another | 9 | the message says so at once; the names that result are not better |
| A new field in a constructor (`Alias`) has to be written into every pattern on it | 1 | the compiler lists them all; a record would have needed none |
| `do` for what goes on after a problem and collects them all (`Resolve.Check`, a class instance of its own) | 27 | names and instances are written with it; without it each is a pyramid |
| An error union | 0 | still none missed: problems are values that add up, not failures |
| A type mistake in 60 modules | – | almost every change built after one or two errors and then did what it should |

What it gave the Rust compiler, as each program had to get the same from both, also programs damaged at random:

- Two types of one name, one of them without `Eq`, ended in an internal error; with different contexts for `Eq` the compiler
  never finished.
- `E Int`, for `type alias E r = { r | x : Int }` of another module, was accepted.
- The fix that adds a class to an annotation broke the annotation if that had a class that does not exist.
- An error in the text of a declaration was followed by others about the same declaration, and a type variable that is not
  declared by others about its uses.

### What was slow, and why

The front end in nuni took 2.2 times as long as the Rust one, now about 1.9 times. Most of what was found was the compiler's to do better (see the
perf log), but two places had to change in the program: `List.length parser.nodes` and `mark parser`, asked for in one branch
after the parser had gone on, kept the parser as it was before, and so the first change to each of its lists copied it. Asked
for before the parser goes on, they cost nothing. Nothing tells the writer: the program is right, only slower with each
declaration. A tool that says which list was copied, and who held it, would have found both at once.

### A take that was lost in a race

`Task.race (Cell.wait pop queue |> Task.map Just) [ Task.sleep 1 |> Task.map (\_ -> Nothing) ]` lost an item about once in
50,000 times: the fiber could let others go first between the take and the `map`, and the timer win there. The test `Cells`
hung for it once in 200 to 500 runs. A `map` no longer lets others go first (`tests/host/TakeAndMap`). An `andThen` after
the take still does, as loops are made of it: nothing tells who writes that but the documentation of `Cell.wait`.

## tally, 2026-12-26

A server that counts visits of a site, with its page of statistics (`programs/tally`, 1,846 lines with the script and the
style), written by Claude.

| What happened | Times | What comes of it |
|---|---|---|
| A queue in a `Cell` as `List.push hit state.waiting`: each push copied the whole list, 5,000 hits/s on 12 cores and fewer than on one. With `::` and a `List.reverse` where it is read: 125,000. The documentation of `Cell` says it; its author wrote it anyway | 1 | done: `Queue` ([queue.md](queue.md)). The second program with it, after the test `Cells` |
| `Dict.size` counts, and was asked for at each new visitor | 1 | a counter beside it; done: a `Dict` knows its size |
| Written by hand: escaping HTML, `%` codes for an address, a cookie read and one written | 4 | open: `Http.cookie`, `Http.setCookie` and `Http.encode` at least. A form was read with `Http.queryValue name { request \| query = body }`, which works and nobody would guess |
| The client's address was nowhere | 1 | done: `client` in `Http.Request` |
| Summing 50,000 hits once a second holds its core for 100 ms, and every request there waits | 1 | open: `Task.compute` |
| Tuples end at three, so keys of a `Dict` and rows for JSON were nested; the JSON was then not what the SQL read | 2 | records for the rows; a record cannot be a key |
| A mistake in SQL is only found when it runs (three, all from names `json_each` has too) | 3 | the tests found them; watch |
| `tick class at = …`: "Expected `=`", not that `class` is a word of the language | 1 | open: the message |
| A helper named `number` and a parameter `number`: shadowing | 1 | watch |
| "Do not interrupt this" is written `Task.finally this (Task.succeed ())` | 1 | watch |
| `nuni build programs/tally` wanted a file, though `check` and `test` take a directory | 1 | done |
| A server told to stop said `Connection: close` but went on answering a client that did not listen, up to 8 s | 1 | done |
| A review found that a batch too big for SQLite was put back and tried again whole for ever, and that a client could fill the memory with new names of browsers. Nothing in the language or its library says what is without a bound | 2 | pieces of 5,000, and limits with an answer of 503 |
| No hash in the library: FNV-1a by hand, which is five lines as `Int` wraps | 1 | open, with the dates and hex already asked for |
| An error union | 0 | the errors are those of SQLite, and responses |

What did not hurt: `do` (26 blocks), rows as JSON in one statement, `deriving`-free `Json.encode` of records, tests that run
the whole service on a database in memory. Six modules checked without an error at first writing.

## A newcomer, a key-value server and an interpreter, 2026-12-26

Three programs written by Claude, and what each ran into: a newcomer who had only `nuni help` and the documentation, a
server that keeps keys in memory and on disk over TCP, and an interpreter for a language like Lua, compared with the same
in Go.

| What happened | Times | What comes of it |
|---|---|---|
| A step or argument of `Task.andThen` that is a `Result` or a `Maybe`: the hint named `Task.succeed` | 3 | done: `Task.fromResult`, and `Result.fromMaybe` before it |
| `<-` where the word `do` is missing, or on a line indented too far: also "I cannot find `a`", about the name it was to give | 2 | done: only the first, and it says what may be missing |
| A line indented deeper than the last goes on with it: "takes 1 argument, but it is given 3" | 2 | done: the hint says so |
| `main = 42`: "not `a`" | 1 | done: "not a number" |
| A record alias beside a constructor of its name: "multiple constructors", of which one is to be seen | 1 | done: it says what makes the other |
| A record changed field by field in a chain of `let`s copied its list at each step | 2 | done: see the [perf log](perf-log.md) |
| A list read after the call that gets the rest of it was copied | 2 | done: read before the call where nobody can tell |
| A program that only computes could not be stopped by SIGTERM | 1 | done: it ends two seconds later |
| `do` is not for a type that is a function by an alias (`State -> Step a`, the front end's `Infer`) | 1 | a type of its own costs 11 % there; watch |
| No `List.span`, `List.indexOf`, `Task.forEach` or `List.update` that hands an element out; `List.last` is there and was not found | 6 | done: added |
| `Ord Bool` missing | 1 | open |
| The front ends differ on 3 of 1,497 damaged programs (`compare.py problems --damage 4`: `types/1-76`, `1-283`, `1-292`): one reports a type mismatch the other leaves out | 3 | open; older than the hashed `Dict` |
| No `fsync`, truncating of a file, or smallest key of a `Dict` | 3 | open; the server's log needs the first |
| To wait so that it can be cancelled, then write so that it cannot, takes care each time | 1 | open, with the spelling of "do not interrupt" |
| A TCP server stopped by SIGTERM ends "by the signal", an HTTP server with 0 | 1 | done: both with 0 |
| `nuni build` prints nothing, also not where the program is | 1 | open |
| `nuni remove shout` does not suggest `me/shout` | 1 | open |
| Unused imports are not reported | 1 | open |
| `Debug.toString` takes quadratic time in how deep a value is | 1 | left: it is for debugging |
| Endless recursion runs for ever with `--release`, and overflows the stack without, where the message does not name the function | 1 | open |
| `Env.args` for `Env.arguments`: "I cannot find", without a hint | 1 | open: a name that begins the same is near |
| Changing an element of an element (a grid) copied the inner list | 1 | done: see the [perf log](perf-log.md) |
| `\a b -> a \|\| b` as a value stopped the compiler; `NaN > 1` was True; `"\u{FFFF}"` was two other characters; memory leaked in some loops | 4 | done, found by random programs compared with each other |
| `port` cannot be a name, though nuni has no ports: `port_` in the records of `Http.serve`, `Tcp.listen` and `Tcp.connect`, and a test that named a variable so did not build | 2 | done: `port` is a name, and the fields are `port` |
