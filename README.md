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

## Where to begin

1. [`Compile`](src/Compile.nuni): the whole way on one page.
2. The languages: [`Syntax`](src/Syntax.nuni), [`Meaning`](src/Meaning.nuni), [`Term`](src/Term.nuni), [`Block`](src/Block.nuni).
3. The way from one to the next, in the order in which `Compile` has them. Each module begins with its idea, a small example, and the paper it is from. Good ones to start with are
   [`Meaning.Infer`](src/Meaning/Infer.nuni), [`Meaning.Exhaustive`](src/Meaning/Exhaustive.nuni) and [`Block.Count`](src/Block/Count.nuni).

## What it knows so far

A thin slice through everything: from a file to a program that runs.

It knows one module `Main`, functions, whole numbers, texts, types with constructors, `if`, `case`, `let` for values, operators, type annotations, and definitions that work for every type.

It does not know, and says so: other modules and the library (but `String.fromInt`), functions as values, `let` functions, lists, tuples, records, `Char`, `Float`, type classes, `do`. `==` and `<` are for whole numbers, texts and
types whose constructors have no parts. It has no optimizations.

## Using it

It needs the runtime in C, which it looks for in a clone of `nuni` beside this directory, and a compiler of C called `cc`.

```sh
nuni build                                  # makes .nuni/Main with the nuni of today
.nuni/Main check FILE                       # says what is wrong
.nuni/Main build FILE OUT                   # makes a program
```

## Tests

```sh
nuni test                                   # each part by itself
python3 tests/compare.py NUNI .nuni/Main    # against the compiler in Rust
```

`tests/programs` are programs, which have to print what is in the file `.txt` beside them, and to end as when the compiler in Rust makes them; they also run once with checks for memory that is used too late or never freed. `tests/mistakes` are programs with mistakes, where both have to
find the same ones. If they differ and this one is right, the file says why.

Two modules are only for tests. `Term.Evaluate` says what a term means, so that all that comes after can be compared with it. `Block.Check` finds a value that is let go too early, twice or never, without running anything.

## License

MIT or Apache-2.0, as you like.
