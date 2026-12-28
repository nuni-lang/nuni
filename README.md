# The compiler of nuni, in nuni

This will take the place of [the one in Rust](https://github.com/nuni-lang/nuni). It is written to be read: four small languages, and functions from one to the next.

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

1. [`Compile`](src/Compile.nuni): the whole way on one page.
2. The languages: [`Syntax`](src/Syntax.nuni), [`Meaning`](src/Meaning.nuni), [`Term`](src/Term.nuni), [`Block`](src/Block.nuni).
3. The way from one to the next, in the order in which `Compile` has them. Each module begins with its idea, a small example, and the paper it is from. Good ones to start with are
   [`Meaning.Infer`](src/Meaning/Infer.nuni), [`Meaning.Exhaustive`](src/Meaning/Exhaustive.nuni) and [`Block.Count`](src/Block/Count.nuni).

## What it knows so far

The whole language and its library: from a project to a program that runs. It can also compile itself.

It knows programs of many modules, also from packages, with all that `import` and `exposing` can say. In them it knows functions, also as values, without a name and within others, numbers, texts, characters, types with constructors and aliases, tuples, records, lists, `if`, `case`, `let`, `do`, operators, type annotations, and definitions that work for every type.

Of the first part, from the text to `Syntax`, it knows everything: it reads the whole language, and lays out any file.

Of a whole project it knows which modules and packages there are, which one each `import` means, in which order they can be checked, and what cannot be checked because of another. `Project` and the modules in it do that.

Type classes it knows as well: classes with others above them, instances, what a definition needs, `deriving`, and numbers of any type.

The library is that of `nuni`, read as any other module is. What it asks of the runtime in C is listed in `Runtime`, a line for each function. The libraries in C that the runtime brings with it, such as SQLite, are compiled when a program first needs them, and kept in `~/.cache/nuni/built`.

A large program is written as many files of C (`C.Part`). After a change only those are compiled that say something else now. Their objects are in `.nuni/objects`.

Programs are optimized in two places. On `Term`, where a function is still an expression: small functions are copied to where they are used, a function that is given another gets a copy for it, a function that gives a function takes the arguments of both at once, a list that is only made to be taken apart is never made, and functions that call each other last become one loop (`Term.Optimize` has the order). On `Block`, where it is known who holds what: a function borrows what it only looks at, an object is read before a part of it changes, what is let go is used again for what is made next, and an object that is always the same is written into the program. Small records, tuples and choices are no objects at all, but their bare parts (`Layout`).

An editor learns from the same check what is wrong, what something is and where it is defined and named, and what can be written at the cursor. It can rename, mend and lay out. A check goes on behind a mistake and keeps what was learned (`Meaning.Facts`), so there are answers about half a program too. `Editor` and the modules in it know them, and `Command.Server` is what the editor talks to.

## Using it

It needs the runtime in C, which it looks for in a clone of `nuni` beside this directory, and a compiler of C called `cc`.

```sh
nuni build                                  # makes .nuni/Main with the nuni of today
.nuni/Main check [--fix] [--json] [PATH]             # says what is wrong with a project, or with a file that is a program by itself
.nuni/Main new DIRECTORY                    # makes a project to begin with
.nuni/Main build [--release] [-o OUT] [PATH]            # makes a program, `.nuni/Main` if nothing else is said
.nuni/Main run [--release] [FILE] [-- ARGUMENT…]        # makes it and goes on as that program
.nuni/Main format [--check] [PATH…]         # lays out these files, or those of the project
.nuni/Main test [--release] [--filter TEXT] [PATH…]    # runs the tests of a project, or those in these files
.nuni/Main bench [--filter TEXT] [PATH…]    # runs its benchmarks
.nuni/Main add [--dev] PLACE [VERSION]        # makes the project depend on a package in a directory or a repository
.nuni/Main remove NAME                      # takes it out again
.nuni/Main update [NAME | --lock]           # takes later versions, or only writes `nuni.lock` again
.nuni/Main tree                             # which package needs which
.nuni/Main doc [NAME]                       # what a module or something in it is for
.nuni/Main explain MISTAKE                  # what a kind of mistake means: `3002`, or `shadowing`
.nuni/Main licenses                         # the licences of what is in a program
.nuni/Main test --watch                     # again after each change of a source; `check`, `build`, `run` and `bench` can do it too
.nuni/Main lsp                              # answers an editor
```

An editor starts the last one itself: its language server for nuni is the absolute path of `.nuni/Main`, with the argument `lsp`.

## Tests

```sh
nuni test                                       # each part by itself, and the cases of the specification
nuni run long/src/Itself.nuni .nuni/Main        # it compiles itself, twice, and both have to be the same: more than a minute
nuni run long/src/Library.nuni .nuni/Main       # the programs in `nuni/tests`, which use all of the library, with checks for memory: some minutes

# Against the compiler in Rust, and gone with it:
python3 tests/imports.py NUNI .nuni/Main            # which module an import means, and what becomes of each module
python3 tests/compare.py NUNI .nuni/Main            # programs, and programs with mistakes
python3 tests/trees.py NUNI .nuni/Main FILE…        # the tree of each file, or its first mistake
python3 tests/formats.py NUNI .nuni/Main FILE…      # how it lays out each file
```

`trees.py` and `formats.py` take any files of nuni, such as those in the repository `nuni` and in the packages. `tests/on_purpose.py` lists the few that differ, and why.

`tests/programs` are programs, some of several modules, which have to print what is in the file `.txt` beside them, and to end as when the compiler in Rust makes them; they also run once with checks for memory that is used too late or never freed. `tests/mistakes` are programs with mistakes, where both have to
find the same ones. If they differ and this one is right, the file says why.

Two modules are only for tests. `Term.Evaluate` says what a term means, so that all that comes after can be compared with it. `Block.Check` finds a value that is let go too early, twice or never, without running anything.

## License

MIT or Apache-2.0, as you like.
