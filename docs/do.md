# `do`: steps one after another

A proposal, 2026-12-25; nothing of it is built. The rules are those of the earlier nuni, less what the library of today
does without.

## What it looks like

From `programs/links`, today:

```elm
signIn service request =
    body request
        |> Task.andThen find
        |> Task.andThen
            (\user ->
                Token.new 16
                    |> Task.andThen
                        (\token ->
                            Cell.update (\sessions -> ( Dict.insert token user sessions, () )) service.sessions
                                |> Task.map (\_ -> answer 201 { token = token })
                        )
            )
```

With `do`:

```elm
signIn service request =
    do
        login <- body request
        user <- find login
        token <- Token.new 16
        Cell.update (\sessions -> ( Dict.insert token user sessions, () )) service.sessions
        Task.succeed (answer 201 { token = token })
```

## The rules

A block has lines that start at one column, as those of `let` and `case` do. A line is one of:

| Line | Means |
|---|---|
| `pattern <- step` | what the step finds has these names in the lines below |
| `step` | a step that finds `()`; for one that finds something else, `_ <- step`, so nothing is lost unseen |
| `let` and definitions below it, without `in` | names for the lines below |
| the last line, an expression | the value of the whole block |

- `p <- step` and what follows it is `step |> andThen (\p -> what follows)`, and nothing else: the same code, speed and use
  of the stack as when written by hand.
- All steps of a block are of one type: all `Task Problem`, or all `Result String`. A step with another error needs its
  `Task.mapError`, as today.
- A pattern is one that always fits, as in a function's parameters.
- A `do` stands wherever an expression may, such as in the branch of a `case`.
- There is no `<-` inside an expression, and no word for "give back this value": it is `Task.succeed x`, `Ok x` or `Just x`,
  as everywhere else.

`do` becomes a keyword. No file in the repository has it as a name, and `<-` is an error today, so no program here changes.

## What it works on

On every type with an instance of a new class in `Basics`:

```elm
class Chain m where
    andThen : (a -> m b) -> m a -> m b
```

The library gets instances for `Task x`, `Result x`, `Maybe` and the decoders of `Json.Decode` and `Sqlite.Decode`. A program
writes one for a type of its own, as the compiler in nuni would for `Infer`. Today's classes can do this: a trial with
such a class ran on `Maybe`, `Result x` and a type that passes a state on.

- `Task.andThen`, `Result.andThen` and the others keep their names and types. `Task` and the two decoders are aliases of
  types in the library's hidden `Host`, so their instances, and the code of these three functions, go there.
- `Basics` exposes `Chain` and not its method, as it does with `Append`: a module may go on having an `andThen` of its own.
- `List` has no instance. One would make `do` mean "for each of", which is `List.concatMap`.
- An instance is for a type, not for an alias, so `Infer` changes from an alias of a function to a type around one. What
  that costs is to be measured, and the front end keeps the alias if it is slower.

## Mistakes, and what is said

- The last line is a `<-` or a `let`: the block has no value yet.
- A step finds something and the line does not name it: write `_ <- …`.
- Steps of two types, such as a `Result` among tasks: which line differs from those above. A `Result` becomes a task with
  `Task.fromResult`, which the library does not have yet and gets.
- `name = value` without `let`: write `let`.
- `<-` outside a `do`.

## What it does not solve

- A loop of many steps written with `do` uses the stack as `andThen` does. It is no loop.
- A `let` before the first `<-` is computed when the block is made, not when the task runs, as a `let` above a task is.

## What changes

1. Syntax: the keyword, `<-`, the block and its messages; `nuni format`, which always puts the lines below the `do`.
2. Names and types: the block becomes `andThen` and functions there, so nothing after type inference knows of it. The
   messages above speak of the block, never of an `andThen` the programmer did not write.
3. The library: `Chain`, its instances, and `Task.fromResult : Result x a -> Task x a`.
4. The front end in nuni learns it too, and still has to agree with the Rust one.
5. `Infer/` and `programs/links` are written again with it, to compare length and speed with what is there now.

Done when each block in the tests compiles to the same Core as its `andThen` by hand, and the 18 benchmark programs are
unchanged.
