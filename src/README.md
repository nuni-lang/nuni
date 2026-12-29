# The compiler of nuni

It is written in nuni, and to be read: four small languages, and functions from one to the next.

```
text -> Syntax -> Meaning -> Term -> Block -> C
```

| Language | Says | Cannot say |
| --- | --- | --- |
| `Syntax` | what was written | what a name means |
| `Meaning` | what each name is, and the type of everything | a name that nobody defined |
| `Term` | what is computed, for types that are all known | a pattern, an open type |
| `Block` | in which order it runs, and who holds which value | a call inside of a call |

What a language cannot say, no later part has to think about.

Each arrow is a function: here is the input, and here is the output. Only `Main` and the modules in `Command` read files, write them or print.

## Where to begin

1. [`Compile`](Compile.nuni): the whole way on one page.
2. The languages: [`Syntax`](Syntax.nuni), [`Meaning`](Meaning.nuni), [`Term`](Term.nuni), [`Block`](Block.nuni).
3. The way from one to the next, in the order in which `Compile` has them. Each module begins with its idea, a small example, and the paper it is from. Good ones to start with are
   [`Meaning.Infer`](Meaning/Infer.nuni), [`Meaning.Exhaustive`](Meaning/Exhaustive.nuni) and [`Block.Count`](Block/Count.nuni).

## What it knows so far

The whole language and its library: from a project to a program that runs. It can also compile itself.

It knows programs of many modules, also from packages, with all that `import` and `exposing` can say. In them it knows functions, also as values, without a name and within others, numbers, texts, characters, types with constructors and aliases, tuples, records, lists, `if`, `case`, `let`, `do`, operators, type annotations, and definitions that work for every type.

Of the first part, from the text to `Syntax`, it knows everything: it reads the whole language, and lays out any file.

Of a whole project it knows which modules and packages there are, which one each `import` means, in which order they can be checked, and what cannot be checked because of another. `Project` and the modules in it do that.

Type classes it knows as well: classes with others above them, instances, what a definition needs, `deriving`, and numbers of any type.

The library is that of `nuni`, read as any other module is. What it asks of the runtime in C is listed in `Runtime`, a line for each function. The libraries in C that the runtime brings with it, such as SQLite, are compiled when a program first needs them, and kept in `~/.cache/nuni/built`.

For a development build a program is written as several files of C (`C.Part`), and a large one as many. After a change only those are compiled that say something else now. Their objects are in `.nuni/objects`.

Programs are optimized in two places. On `Term`, where a function is still an expression: small functions are copied to where they are used, a function that is given another gets a copy for it, a function that gives a function takes the arguments of both at once, a list that is only made to be taken apart is never made, and functions that call each other last become one loop (`Term.Optimize` has the order). On `Block`, where it is known who holds what: a function borrows what it only looks at, an object is read before a part of it changes, what is let go is used again for what is made next, and an object that is always the same is written into the program. Small records, tuples and choices are no objects at all, but their bare parts (`Layout`).

An editor learns from the same check what is wrong, what something is and where it is defined and named, and what can be written at the cursor. It can rename, mend, lay out, and import what is not imported yet. A check goes on behind a mistake and keeps what was learned (`Meaning.Facts`), so there are answers about half a program too. `Editor` and the modules in it know them, and `Command.Server` is what the editor talks to.

## Using it

It needs a compiler of C called `cc`, and finds `library` and `runtime` in the nearest directory above itself that has them.

```sh
nuni build                  # makes .nuni/Main, with the compiler that was made here before
.nuni/Main help             # every command
.nuni/Main help build       # one of them
```

Each version is built with the one before, as the source uses what the language has since then: several patterns for a branch, conditions, and the rest of [`docs/patterns.md`](../docs/patterns.md). Until December 2026 there was a compiler in Rust, which does not know that. The last commit whose `src` it can build is `61f57fe`, and what comes out of that builds all that follow.

For an editor, the language server of nuni is the absolute path of `.nuni/Main` with the argument `lsp`.

## Tests

```sh
nuni test                                       # each part by itself, and the cases of the specification
nuni run long/src/Itself.nuni .nuni/Main        # it compiles itself, twice, and both have to be the same: more than a minute
nuni run long/src/Library.nuni .nuni/Main       # the programs in `tests`, which use all of the library, and those in `tests/programs`, with checks for memory: many minutes; `run`, `core`, `host`, `programs` or names for a part
nuni run long/src/Host.nuni .nuni/Main          # servers with many clients, TLS, signals, a terminal, six cores, the thread sanitizer, and programs with little memory: some minutes; names for a part
nuni run long/src/Sessions.nuni .nuni/Main      # the commands, as somebody types them at a terminal: `long/sessions`

# More programs made at random than those of `nuni test`, and what they do when they run:
NUNI_RANDOM=1000-2000 NUNI_RANDOM_MATCH=1000-2000 NUNI_RANDOM_OUT=DIRECTORY nuni test tests/RandomProgramTest.nuni
nuni run long/src/RandomPrograms.nuni .nuni/Main DIRECTORY
```

`tests/cases` has a small program for each rule of the specification that is broken, and for each that is just kept, with everything that is said about it and where. `tests/CasesTest.nuni` checks them, and also that each kind of mistake has a case. A new case is written without its messages; `RECORD=1 nuni test tests/CasesTest.nuni` adds what is said now, and who does that reads all that has changed. `tests/recorded` has the trees and the layout of the files of the specification, and `tests/RecordedTest.nuni` records them in the same way. `tests/DamageTest.nuni` damages real files at random.

`tests/programs` are programs, some of several modules, which have to print what is in the file `.out` beside them, and to say what is in `.err` on the standard error, and to end as they should; they also run once with checks for memory that is used too late or never freed.

`runtime/tests` are programs in C that call the runtime as it is, for what a program in nuni seldom comes to. `tests/RuntimeTest.nuni` makes each as a release is and with the checks of the compiler of C, and has a few mistakes that these checks must find.

`Random.Program` makes programs at random, which have right types and an end. Each has to say and give the same after each pass on `Term` as before the first (`Random.Judge`).

Two modules are only for tests. `Term.Evaluate` says what a term means, so that all that comes after can be compared with it. `Block.Check` finds a value that is let go too early, twice or never, without running anything.
