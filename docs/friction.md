# Friction

What writing real programs in nuni showed. One line per annoyance: what was written, what
happened, how often, and what came of it. A new language feature needs two entries from real
programs and a library attempt that fell short; a missing function,
a poor message or a bug needs one. Whoever writes the program adds the line, the owner's by hand.

The programs in `programs/` that this is about were there to try the language. They were removed on 2026-12-27; `22e13c7f` is the last commit that has them.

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
| `File.info` follows links, so a program that walks directories goes round in a loop of links until the system stops it | 2 programs | done: `File.info` follows them still, and `File.readLink` says whether a path is a link and where it leads |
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
| A queue in a `Cell` as `List.push hit state.waiting`: each push copied the whole list, 5,000 hits/s on 12 cores and fewer than on one. With `::` and a `List.reverse` where it is read: 125,000. The documentation of `Cell` says it; its author wrote it anyway | 1 | done: `Channel` ([channel.md](channel.md)). The second program with it, after the test `Cells` |
| `Dict.size` counts, and was asked for at each new visitor | 1 | a counter beside it; done: a `Dict` knows its size |
| Written by hand: escaping HTML, `%` codes for an address, a cookie read and one written | 4 | done: `Html`, `Http.cookie`, `Http.withCookie`, `Http.readForm`. A form was read with `Http.queryValue name { request \| query = body }`, which works and nobody would guess |
| The client's address was nowhere | 1 | done: `client` in `Http.Request` |
| Summing 50,000 hits once a second holds its core for 100 ms, and every request there waits | 1 | done: `Task.compute` |
| Tuples end at three, so keys of a `Dict` and rows for JSON were nested; the JSON was then not what the SQL read | 2 | records for the rows; a record cannot be a key |
| A mistake in SQL is only found when it runs (three, all from names `json_each` has too) | 3 | the tests found them; watch |
| `tick class at = …`: "Expected `=`", not that `class` is a word of the language | 1 | done |
| A helper named `number` and a parameter `number`: shadowing | 1 | watch |
| "Do not interrupt this" is written `Task.finally this (Task.succeed ())` | 1 | watch |
| `nuni build programs/tally` wanted a file, though `check` and `test` take a directory | 1 | done |
| A server told to stop said `Connection: close` but went on answering a client that did not listen, up to 8 s | 1 | done |
| A review found that a batch too big for SQLite was put back and tried again whole for ever, and that a client could fill the memory with new names of browsers. Nothing in the language or its library says what is without a bound | 2 | pieces of 5,000, and limits with an answer of 503 |
| No hash in the library: FNV-1a by hand, which is five lines as `Int` wraps | 1 | done: `Crypto`; dates and hex are still open |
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
| `Ord Bool` missing | 1 | done: `False < True`, and `Nothing < Just x` |
| The front ends differ on 3 of 1,497 damaged programs (`compare.py problems --damage 4`: `types/1-76`, `1-283`, `1-292`), on 7 of 1,494 with `--damage 11`: mostly one reports a type mismatch the other leaves out | 10 | open; older than the hashed `Dict` |
| No `fsync`, truncating of a file, or smallest key of a `Dict` | 3 | the first two are done: `File.sync`, `File.truncate` |
| The library got a `Date` and a `Url`, and `tally` and `links`, which had modules of those names, did not build any more | 2 | done: a project's own module comes before the library's, but for the nine that every module imports |
| To wait so that it can be cancelled, then write so that it cannot, takes care each time | 1 | open, with the spelling of "do not interrupt" |
| A TCP server stopped by SIGTERM ends "by the signal", an HTTP server with 0 | 1 | done: both with 0 |
| `nuni build` prints nothing, also not where the program is | 1 | done |
| `nuni remove shout` does not suggest `me/shout` | 1 | done |
| Unused imports are not reported | 1 | done: `nuni check` says so, and `--fix` and the editors remove them |
| `Debug.toString` takes quadratic time in how deep a value is | 1 | left: it is for debugging |
| Endless recursion runs for ever with `--release`, and overflows the stack without, where the message does not name the function | 1 | done: a program that stops names the functions it was in. The C compiler can make a loop of the recursion, which then has no stack to overflow |
| `Env.args` for `Env.arguments`: "I cannot find", without a hint | 1 | done |
| Changing an element of an element (a grid) copied the inner list | 1 | done: see the [perf log](perf-log.md) |
| `\a b -> a \|\| b` as a value stopped the compiler; `NaN > 1` was True; `"\u{FFFF}"` was two other characters; memory leaked in some loops | 4 | done, found by random programs compared with each other |
| `port` cannot be a name, though nuni has no ports: `port_` in the records of `Http.serve`, `Tcp.listen` and `Tcp.connect`, and a test that named a variable so did not build | 2 | done: `port` is a name, and the fields are `port` |
| `nuni check` refuses a `main` in any module that is not a program, `nuni run` accepts it: `Html.main` | 1 | done: a `main` that is a function is one like any other, but in the module `Main` |
| `let otherwise = f state` for a branch that is rarely taken runs each time, and holds what it uses, so that changes copy it. Elm does the same, but copies always | 6 | open: the compiler could move a `let` into the only branches that use it, when it has no effect |
| No `List.dropLast`: `List.take (List.length xs - 1) xs` copies | 1 | done: `List.dropLast`; it copies too |
| Keeping the state from before a step for the message of its error makes each step copy: it is not seen while writing | 3 | open: the function that fails reports the error itself. A small compiler by Codex kept its state for each line that may fail and added code with `List.push`: 8,000 lines took 412 ms, and 12 ms with `::` and one `List.reverse` |
| A `Json.Decode.Value` cannot be looked into by pattern, `Toml.Value` can | 1 | done: `Json.Value` |
| `String.trim` removes Unicode spaces too, and formats mean those of ASCII | 1 | open |
| `String.words ""` is `[ "" ]`, as in Elm | 1 | done: `[]` |
| `{ version }` in a pattern is refused in a module with a `version` of its own, so the field of `Cli`'s record is called `release` | 1 | shadowing stays refused; `{ version = release }` gives the field another name, in the compiler in nuni |

## Building the tests of `postgres`

A new field in a record that much of the package holds has `nuni test` compile nearly all of its C again: 13 s, with 11 C compilers at once and 115 s of processor
time, where a small change takes 4 to 5 s. Two such builds at once, on a busy computer, did not end in 50 s and looked like tests that hang, as `nuni test` says
nothing until they have run. It says now that it is building.

## Making the library ready to stay

| What happened | Times | What comes of it |
|---|---|---|
| Code that goes through text by bytes uses `String.slice`, which counts characters; the functions that count bytes are only inside of the library | 1 | open: they can be added |
| A name that is missing because an `import` with the same name took the place of the module meant: the message does not say so | 1 | open: a hint can be added |
| `File.Error` and `Archive.Error` in one message were both `Error` | 1 | done: the message names the module when two types share a name |
| A connection to a server that is gone without a word waited for ever | 2 | done: TCP asks after 30 seconds, and the connection fails about a minute after |

## The compiler in nuni

| What happened | Times | What comes of it |
|---|---|---|
| A recursion that wraps the function it is given in another one at each step, as in `List.foldr step (\inside -> body) definitions`, is copied for each function: 77 copies of one function, some with 28 parameters, all in one C function of 9,560 lines. gcc did not end in two minutes, and without it takes 37 s | 2 | open: written as a plain recursion over the list. The compiler could stop after a few copies that are each deeper than the one before |
| `nuni build --release` of 8,500 lines takes 37 s, nearly all of it in gcc, for 6.3 MB of C in one file | 1 | open: a development build takes a few seconds |
| No `List.uniqueBy` | 1 | open |
| A comment cannot speak of the sign that begins one, as comments nest | 2 | open: only the message could say so |
| `format` writes over the old file, so a full disk in that moment leaves half a program. `File.write` beside it and `File.rename` would be safe, but the new file would not have the permissions of the old one, and `File` does not know them | 1 | open: permissions in `File`, or one function that replaces a file and keeps them. The Rust compiler does the latter |
| An argument is computed before the call, also where it is only a plan for later: `map2 f (step a) (step b)` makes the plan for `b`, with all below it, although `a` could have said that `b` is done already. It took twice as long for each level, and in `do` it does not happen | 1 | as decided. A `do` for steps that remember something |
| A `let` runs at once, so a value that is only good after a check cannot be named above the check | 1 | as decided: the check comes first |
| `Path.join` puts an absolute path behind the directory, so a path that somebody wrote needs a look at its first character before | 2 | open: a `Path.resolve` could do what every shell does. `Project.Way` in the compiler has it |
| No `Dict.filterMap`, `Maybe.filter`, `Result.combine`, `List.splitAt` and `List.count`: each was typed from memory once or more, and written out with what there is | 6 | open |
| A directory with all that is in it can only be removed by hand, one file after the other | 2 | open: it would have to say what it does with links |
| `check --fix` renames a misspelt name too, where one only wanted the imports gone | 1 | done in the new compiler: `--fix` removes what is not used and does nothing else |
