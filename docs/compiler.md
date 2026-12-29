# The compiler in nuni

Agreed on 2026-12-27. The repository `compiler` has the first slice. The owner's words: no port of the compiler in Rust, but one in idiomatic nuni, "very elegant and academic", tightly organized and well commented
throughout. Codex (Astra 6.3) made a design of its own before it saw this one, and then reviewed this one. Where it changed something is said at the end.

## The idea

A compiler is a chain of translations. A text becomes a tree, the names and types in it are found, and step by step it becomes something a processor can do. The program should read
like that: **four small languages, and functions from one to the next.** Whoever opens it can read it from front to back, like a book on compilers that happens to run.

The [specification](spec/00-introduction.md), the library, the runtime in C and all tests stay. How the Rust compiler is built does not: most of its trees are tables of numbers that
point into other tables. In nuni a tree is a tree.

## The four languages, with one example

```nuni
orZero : Maybe Int -> Int
orZero m =
    case m of
        Just n -> n
        Nothing -> 0
```

| Language | Says | The example | Cannot say |
|---|---|---|---|
| **Syntax** | what was written, comments and mistakes too | a `case` with two branches | what a name means |
| **Meaning** | what each name is, and later the type of everything | `m` is the parameter, a `Maybe Int`; `Just` is that of `Maybe` | a name that nobody defined |
| **Term** | what is computed, for types that are all known | is `m` the second constructor? then its first part, else 0 | a pattern, a class, an open type |
| **Blocks** | in which order it runs, and who holds which value | test `m`, go to block 1 or 2; `m` is let go in both | a call inside of a call |

The last column is the point: what a language cannot say, no later part has to think about.

A tree has what belongs to it as a note, so that `Meaning` is one language before and after its types are known, and a function that does not care works on both:

```nuni
type Expression note use
    = Use note use
    | Apply note (Expression note use) (List (Expression note use))
    | Choose note (Expression note use) (List ( Pattern note, Expression note use ))


type alias Resolved =
    Expression Span Name


type alias Typed =
    Expression { span : Span, tipe : Type } { name : Name, at : List Type }
```

In the same way a `Block` has plain steps before references are counted, and counted steps after: the one cannot be taken for the other. Only a program without mistakes becomes a `Typed` one;
an editor gets what is known of a program with some.

`Syntax` keeps every byte of the file, also comments and what nobody understands. So the formatter and the editor use the same tree as the compiler, and there is no second one.

A type can be small and still endless to write out: a pair of a pair of a pair, thirty deep, has a billion parts, but only thirty different ones. So a finished type has a number, and
equal types have the same one:

```nuni
type Type
    = Type Int Shape
```

Reading one is an ordinary `case` on its shape. Whoever compares two, or remembers what is done, uses the number.

## The translations

Each is one idea with a name in the literature, and its module says which.

| From, to | What happens | After |
|---|---|---|
| text → Syntax | words, then a tree; goes on after a mistake | recursive descent; Landin's rule for indentation |
| Syntax → Meaning | which definition each name means | lexical scope; Tarjan for what depends on what |
| Meaning | types, records, classes | Damas and Milner; Rémy; Gaster and Jones; Jones |
| | does a `case` forget a value? | Maranget, *Warnings for pattern matching* |
| Meaning → Term | a copy of each function for each type it is used at | Weeks, *Whole-program compilation in MLton* |
| | patterns become questions | Maranget, *Compiling pattern matching to good decision trees* |
| Term | copy small functions, simplify, join loops | Peyton Jones and Marlow, *Secrets of the Glasgow Haskell Compiler inliner*; Wadler, *Deforestation* |
| Term → Blocks | one step after the other | Flanagan and others, *The essence of compiling with continuations* |
| Blocks | who counts, what is only borrowed, what is used again | Reinking and others, *Perceus*; Ullrich and de Moura, *Counting immutable beans* |
| Blocks → C | written out | |

**What they all owe.** An optimization may not change what a program does, nor in which order. In

```nuni
let
    x =
        Debug.log "here" 1
in
2
```

the answer is 2, and the message must still appear. This is the hardest promise of the whole compiler. So which top-level values have to run is decided before anything is simplified, and one table says of each
primitive whether it does something, can stop the program, or neither.

The optimizations of today are not dropped for beauty: what nuni makes must stay as fast and small as it is. But one short module says in which order they run, and why each stands where it does.

## How the code reads

Two pieces are written, as a [small project](compiler) with tests that pass. **They are what this plan should be judged by.**

- **[Exhaustive.nuni](compiler/src/Exhaustive.nuni)**: which values a `case` forgets. The header explains the idea of the paper with a small table, step by step, and the code is that idea. A test
  compares it with trying all values, for every `case` on two `Bool`s with up to three branches.
- **[Infer.nuni](compiler/src/Infer.nuni)**: the types of a small language. The rule from the textbook stands above the code that follows it:

  ```nuni
          --  f : a -> b    x : a
          -- ─────────────────────
          --  f x : b
          Call function argument ->
              do
                  called <- infer scope function
                  ( parameter, result ) <- asFunction called
                  given <- infer scope argument
                  fits <- unify given parameter
                  succeed (if fits then result else Wrong)
  ```

Its benchmark (`nuni bench` there) types 295,000 expressions in about 22 ms, so this style is not slow. But 1,000 definitions, one after the other, take 85 ms: the textbook looks through all of them again for
each. Rémy's levels do without that, and the compiler has them.

## Rules for the code

1. **A module answers one question**, and its header begins with it. 100 to 300 lines; one of more than 400 needs a reason.
2. **The header explains the idea** to somebody who knows nuni but not compilers: with a small example, what has to be so before, what is so after, and the paper.
3. **Everything exposed is documented, and so is every decision that is not obvious**: why a check is needed, why an order matters, what goes wrong without it. A comment never repeats the code.
4. **Each such check has a test that fails without it.**
5. **Idiomatic nuni**: types that leave no room for wrong states, small pure functions, `do` where one step follows another. No clever operators, no framework for passes, no module called `Utils`.
6. **Fast and ugly needs proof.** The clear version comes first. If a measurement shows it to be too slow, the faster one stands in one module behind the same functions, says what was measured, and the clear one
   stays as its test.
7. **Imports go one way**, from the back of the book to the front, and the compiler knows nothing of the editor or the command line. CI checks this, the format, and that what is exposed is documented.
8. **Large programs are thought of**: what gets smaller at each step, and whether a list with a million parts needs a million places on the stack.
9. **The type comes first, and says what a function means**, not who calls it today. What changes a thing gives back such a thing: `format : File -> File`, so that `format (format file) == format file` can be said and tested. Files, printing
   and what to do with a result are for the command line.

A machine cannot check whether something reads well. So each part goes to Astra, which gets the module alone and has to explain the idea and follow an example through it. What it cannot explain is not done. Then it
goes to you.

## How we know that it is right

The Rust compiler is asked for answers, and its code is not a model. For the same program both must agree on: accepted or not, which error and where, the types, and what the program prints and how it ends.
The words of a message may be better. If the two disagree, the specification decides; it has been Rust that was wrong before.

- All programs of this repository, the same damaged at random, and the packages.
- Each translation has examples that can be read: a small program, and what becomes of it.
- Each language has a checker: that names are bound, types fit, and each reference that is owned is given away or let go exactly once on every way through.
- `Term` has a small interpreter, which says what the language means. The compiled program must agree with it.
- Last, it compiles itself: the one built by Rust builds a second, that a third, and the C of the last two is the same byte for byte.

It takes the place of the Rust compiler when nothing of this is open, on both processors, and no program it makes is slower or larger than today beyond noise.

## The order

| | What | What there is then |
|---|---|---|
| 1 | The two examples | the style, to be judged now |
| 2 | **One thread through everything**: functions, whole numbers, text, `if` and `case`, from the file to the running program | a tiny compiler that shows the whole order |
| 3 | Text → Syntax, all of it | `format` |
| 4 | Projects and imports, names, types, classes, patterns, all messages | `check`, and the server for editors |
| 5 | Term and Blocks for the whole language, simply counted | `build`, `run`, `test`; the programs are still slow |
| 6 | One optimization after the other, each with its measurement | programs as fast as today |
| 7 | Installing and publishing packages, `doc`, `bench`; it compiles itself | the replacement |

Steps 1 to 3 are done (2026-12-27). Of step 4, these parts are there: projects, imports and the order of modules; programs of several modules, with one table of types for all; and type classes, with `deriving`. The rest of
the language and the real library are there too, and it compiles itself to the same C twice (2026-12-28). Programs with SQLite, cryptography and compression are linked, too. Messages say why a type is needed and what may have been meant, and imports without a use are told and removed by `check --fix`. The server for editors is there as well.
Of step 6 there are (2026-12-28), on terms (`Term.Optimize`): simplifying and copying small functions, a copy of a function for each function it is given, taking the arguments of a function and of the function it gives at once (`Term.Arity`), which steps with a state need, joining a function that makes a list with the one that takes it apart, asking a list
for its size, taking an element out of its list while it is changed, making lists in a loop, sorting by numbers (`Term.Sort`), and one loop for functions that call each other last (`Term.Merge`). On blocks: lending what a function only looks at (`Block.Lend`),
taking objects apart and using their memory again (`Block.Reuse`), reading what is still needed of an object before a part of it changes (`Block.Early`), building a list in the memory of the one that is walked (`Block.Refill`), and making an object before one of its parts is there, so that a function that copies a tree or a stack is a loop (`Block.Ahead`), and writing objects that are always the same into the program (`Block.Constant`).
Small records, tuples, `Maybe`, `Result` and other small choices are held as their bare parts (`Layout`).
Against the Rust compiler, the programs of `bench/programs` take 0.7 to 1.25 times as long; before all this it was up to 73 times. The slowest are `Parse`, `Lookup` and `Words`. All programs of `tests` that need no server or terminal of their own are right. Whoever changes an optimization measures them before the commit: a rule that made the compiler itself faster made `Lists` three times as slow.

Of step 7 there are all commands of `nuni`, and building a large program in parts. What is different from the Rust compiler, on purpose:

- `check --json` prints one object for each mistake. It takes the place of `--message-format`, whose `short` only our own tests used; the others get it when something needs it.
- `--watch` waits until the system says that a file changed, and looks at nothing meanwhile.
- `check --fix` only removes imports that are not used.

**Packages are chosen by a pure function** (`Project.Needs`). What a package needs is only known when one has its files, and those may be far away. So the function answers with a place that somebody has to look at, `Command.Needs` looks there, fetches what is missing, and asks again. The tests give it a world of a few texts. `Project.Edit` changes one line of `nuni.toml` and leaves the rest as somebody wrote it; what comes out is read again, and if it does not say what it should, nothing is written.

**A large program is several files of C** (`C.Part`), which are compiled side by side, and only those that say something new. This compiler is 30 MB of C with 12,000 functions. As one file, a development build of it did not end within two minutes.
As 128 files it takes about 70 seconds the first time, and about 16 after a small change, of which 10 were for making the C (7 since a joined function asks for none that contains it, `Term.Fuse`). What was decided:

- A function is called by where it comes from, how its values are held and, if there are several such copies, what it does, and not by its place in the program. That is most of the gain: a new use of `List.filter` had all files compiled again when copies that are alike were counted, and now 5.
- Only functions and values are shared between files. Texts, constants and types are in each file that needs them, with numbers of its own.
- The runtime stays as it is written, one text where everything is `static`. `C.Runtime.split` makes a header and a source of it.
- A release build stays one file, as the compiler of C then sees everything at once. Large ones are compiled by four processes (`-flto=4`).

For the classes it was decided:

- A scheme has a context, and what a use needs of a type is collected and solved where a definition becomes general. A use keeps only its types: instances are global, so `Term.Specialize` can find the instance from them.
- What an instance defines is an ordinary definition with a name of its own, and the default of a method is the definition of the method's name.
- A short library in nuni stood in for the real one until all of that could be read. It is now only in the tests, where a small library makes small examples.
- `Debug.toString` and the hash of a key of a `Dict` are definitions that `Meaning.Derive` writes for each type, as it does for `Eq` and `Ord`. The runtime needs to know no types for them.
- A definition that needs copies at larger and larger types is found before the first copy is made (`Term.Specialize.Growing`), as the specification says (types.termination): by how types go from one variable to another, and whether one grows on a way that leads back to it.
- Two things about the rest of a record are as in the Rust compiler, and could be stricter. A definition whose parameter has to be a record, but whose type does not show it, can be called with another type. And if an alias extends a record that has the same field, whether
  a call is accepted can depend on the order of the arguments. Neither lets a program do something wrong.

For what comes next it is decided, after a review by Codex:

- The order: aliases, `()`, pairs and triples, records without and then with a rest, lists, `Char`, `Float`. Each goes the whole way to a running program before the next begins.
- An alias is known by its kind while kinds are checked, and is gone after that. No later part knows of one.
- `()`, pairs and triples are no shapes of their own. Each is an ordinary type with one constructor, whose name nobody can write (`Meaning.Known`). So kinds, inference, instances, patterns and the program made of them know nothing of tuples; only what reads and what writes for a person does.
- A record is one more shape of a type: its fields in the order of their names, and a rest, if it has one, that is an ordinary part of the type. So a rest can be an unknown, a variable or another record, and nothing needs a second kind of variable. `Meaning.Type.make` puts a record into the one form it has, so that equal records have one number.
- `Eq` of a record is `Eq` of each field and of the rest, which are ordinary needs. The instance is made for each concrete record, and compares fields by their own instances.
- A list is three things to three parts. A pattern sees a type with the constructors `[]` and `::` (`Meaning.Known`), so nothing had to be added to find what a `case` forgets. A written list stays one row of elements, however long it is. And at the end it is one value of two words, a block and
  a place in it (`Layout.Slice`), so the rest of a list is made without making anything.
- No function is within another after `Term.Specialize`: what one needs of the place where it is written are its first parameters. A function as a value holds these, and has a second entrance in C, where every argument and the result is one word. So a call of a known function costs what it
  costs in C, and only one that nobody knows goes the long way. A function of a `let` has a copy for each type, as one of a module does, and those that need each other call each other directly.
- `p <- e` in a `do` keeps its place in the tree (`Meaning.Chain`), as its lines are checked from the first to the last, and becomes a call of `andThen` only when it is translated. `( a, b ) = e` in a `let` is a `case`, or a definition for each name if the names can have several types.
- An annotation in a `let` can speak of the variables of the annotations around it. A variable has the level of its definition, as an unknown does, so that no type further out can have it.
- What is always the same is written into the program as data (`Block.Constant`), and not made by it. A table with 4,000 records takes 1 second to compile, and took 39 when each was a few lines of C.
- The order in which fields are written is that in which they are computed, and stays in the tree. Only the type sorts them.

`ConformanceTest` counts how far it is: of the 422 cases of the specification 403 are right, 19 differ on purpose, and none is wrong or unknown.

Step 2 is not a sketch to throw away: it has the final four languages, the real runtime and the real way of counting, and only knows fewer words. It comes this early because after it you see the whole
organization, while changing it still costs little.

## The server for editors

It is there, as `compiler lsp`. `check : Project -> Report` stayed as it was, and the server is one more reader of the report.

| Module | What it does |
| --- | --- |
| `Meaning.Facts` | which names are written where, and what each means. Noted while names are resolved, as a later tree no longer has imports, aliases or annotations |
| `Editor`, `Editor.Describe` | pure: what can be said about a place: its type, its documentation, its definition, its uses |
| `Editor.Complete` | pure: what can be written at the cursor |
| `Editor.Change` | pure: the changes of the text that rename, format or mend something |
| `Editor.Protocol`, `Editor.Answer` | pure: the messages of the protocol in JSON, and how it counts characters |
| `Command.Server` | which files are open, and when to check their projects |

What was decided:

- **The report has facts about every module,** also those with mistakes and those that need them. A check goes on behind a mistake, and only does not tell what may come from it. `BrokenTest` takes each word out of a program in turn, so nothing later may take for granted that
  what is before it was right.
- **Completion needs no rules of its own about what is visible.** A name that nobody has is put at the cursor, and that one module is checked again. The search for it fails, and knows what it would have found. That takes 2 to 25 ms.
- **Renaming is tried out:** the project is checked with the new name, and every name has to mean what it did.
- **A check begins at the first module that is new,** with what was known there. So the last mistake shows after 0.4 to 0.9 s in this compiler with its 174 modules, and 1.1 s the first time. The server waits 0.1 s of that for the next key. This was measured with a development build.
  What depends on what is not looked at, so it cannot be wrong either.

It does not know yet what is named in a comment, nor the places of a field: a field is defined nowhere, and can be in many types.

Still open from the review of the messages (Astra, 2026-12-28):

- A mistake in the syntax is shown at the next word. It should be where something is missing: after `2` in a list that is not closed.
- A problem should be able to show a second place, such as the definition that already has a name.
- `1 == 2 == 3` needs a hint of its own, as parentheses do not solve it. `String.toInt` as a hint should say that it can give `Nothing`.
- `Meaning.Infer` finds out from places in the text whether something was an operator or a negation. The resolved tree should say it.

## To decide on the way

- **Where the library is.** Rust puts the library and the runtime into the program `nuni`; nuni has nothing for that. I recommend a directory beside the program, as Go has it.
  Until then `compiler` reads both from `nuni` next to it, so that nothing is there twice.

## What step 3 does differently from the Rust compiler

It reads and lays out all 3,280 files of nuni here as the Rust compiler does, but for these, which are meant so:

- A carriage return without a line end after it counts as nothing, everywhere. In Rust that depends on where it is.
- `infix` outside of the library is told by the part that finds names, and not by the grammar, so that the library itself can be read.
- There is no limit of 512 levels.
- `(..)` has no spaces inside, also with a comment there.
- `::--` stays one word when it is laid out.
- No type variable is called `where` or `deriving`, also not in `{ where | x : Int }`. The specification says so, and Rust allows this one.
- Files that Rust refuses to lay out, with an "internal error", are laid out: where a text or a comment of several lines ends too far to the left for what follows it, and where a comment and a blank line come before an element of a list or
  before the header.

In names and types, the specification decides against the Rust compiler in one more case so far: a module cannot define a type `List`, as every module has the built-in one.

## What can be promised, and what not

Promised: it is written new, by these rules, and a part is not done before it reads well.

Not promised:

- That all of it is equally beautiful. The reader of words, the unifier and the counting of references do most of the work, and speed will ask for something there. Rule 6 keeps that small and explained.
- How long it becomes and how fast it is itself. The Rust compiler has about 63,000 lines without its test tools; the earlier front end in nuni had 19,800, and was a port.

## What the review changed

Astra came to the same four languages, to trees in the place of tables, and to Rust as a source of answers only. It also

- wanted equal types to be shared and not just trees, and was right: a test that passes today would have a billion parts to walk through. The form with a number is its;
- first wanted the front end nearly complete before the rest, and now finds one thread through everything better;
- found that the first version of `Infer` hid some mistakes and told others twice, and `Exhaustive` gave its answers in another order than nuni does. Both are fixed and tested;
- asked for the paragraph on what optimizations owe, for the two forms of `Block`, and for a checker for each language.

## When it is right

The owner decided on 2026-12-28: first right, then fast. It is right when all of this holds on one commit, with nothing known to be wrong:

- [x] Random programs: the same result, the same effects in the same order and the same stop before and after each optimization, for 100,000 of them, and for some thousands also as compiled programs with checks for memory. (110,000, and 15,000 with the new patterns.)
- [x] Each optimization has tests of its own, for what it does and for what it must leave alone, and breaking one of its conditions makes a test fail. (2026-12-29: 536 conditions were broken one by one, and 496 make a test fail. Of the other 40, most say what another one says already; three only make worse code, and for one, `not (Type.isClosed is)` in `Term/Specialize/Once.nuni`, nobody knows yet why it changes nothing. Not tried: `Block/Paths`, `Block/Check`, and `Copy`, `Growing`, `Pattern`, `Runtime` and `Uses` of `Term/Specialize`.)
- [x] Each kind of mistake has a test with its text and place. Each rule of the specification has a program that breaks it. (`tests/cases`, 1,065 of them.)
- [x] Damaged source files never stop the compiler. (12,500 of them did not, and again some thousands with the new patterns.)
- [x] No test needs the compiler in Rust any more. (The compiler is built and tested with itself.)
- [x] The tests of all packages pass, also with real servers for Postgres and Redis (2026-12-28).
- [x] The programs in `tests/host`, on x86-64 and on ARM, with checks for memory (2026-12-29, on GitHub).
- [x] The server for editors, in a real editor. (Helix; after 96 rounds of quick changes its marks were those of `check`.)
- [x] A new program of some size, written with it from the beginning. (Three: accounts with ten commands, a web service with SQLite, and one with the rest of the language.)
- [ ] The commands, as somebody types them (`long/sessions`), and nearly every function of the compiler is reached by a test (2026-12-28: 823 of 921, before the sessions; not counted again since).
- [ ] No program takes time or memory that grows faster than its input without a reason. Known on 2026-12-29, and left for the time when it is made fast:
    - A term 10,000 levels deep takes four seconds to check, and twice as deep four times as long.
    - A list is copied if an old element is read after `List.set`, in the same expression: `f (List.set i 0 xs) (List.get i xs)`. The compiler in Rust read the element first (`look.rs` in `last-rust`).
    - A record of 1,000 fields needs 235 MB to compile, one of 3,000 needs 1.8 GB.
    - A `case` with a list pattern of 4,000 elements takes 5 s, a sum of 16,000 terms 6 s, and a `case` on two values with 2,000 branches for each 15 s.
    - A message says all of a type, also if that is 23 KB.

For the time after that: a `case` on texts compares one after the other, about 2.2 ns for each (2026-12-28). With 200 routes in `case Http.segments request of`, the last is found in 510 ns, of which 58 are for the segments. Questions about the length and then the bytes, or a search among the sorted texts, would make that nearly the same for all.

What the 692 tests before that had not found, all on the first day: a loop over a list lost what it did with each element, `case [ x ] of` lost `x`, a function that gives a function did its work twice, values of a module came after `main` had begun, a list was copied for each element of a page, and `run` refused a program because of its tests.
