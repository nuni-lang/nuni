# `do`: steps one after another

Built on 2026-12-25. The rules are those of the earlier nuni, less what the library of today does without. In the
[specification](spec/00-introduction.md) they are `layout.do`, `grammar.expr.do`, `names.do` and `types.do`.

## What it looks like

From `programs/links`, a program that was removed since (`22e13c7f` has it), as it was before:

```nuni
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

```nuni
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
- `then`, `else`, `of`, `in`, a comma and a closing bracket start no line, so they may stand at the lines' column.
- There is no `<-` inside an expression, and no word for "give back this value": it is `Task.succeed x`, `Ok x` or `Just x`,
  as everywhere else.

`do` is a keyword, but can be the name of a field.

## What it works on

On every type with an instance of a new class in `Basics`:

```nuni
class Chain m where
    andThen : (a -> m b) -> m a -> m b
```

The library gets instances for `Task x`, `Result x`, `Maybe` and the decoders of `Json.Decode` and `Sqlite.Decode`. A program
writes one for a type of its own, as `tests/run/do_own_type.nuni` does for a parser.

- `Task.andThen`, `Result.andThen` and the others keep their names and types. `Task` and the two decoders are aliases of
  types in the library's hidden `Host`, so their instances, and the code of these three functions, go there.
- `Basics` exposes `Chain` and not its method, as it does with `Append`: a module may go on having an `andThen` of its own.
- `List` has no instance. One would make `do` mean "for each of", which is `List.concatMap`.
- An instance is for a type, not for an alias. `Infer` of the front end in nuni is an alias of a function and stays one:
  as a type around it, with `do`, the front end takes 7 % longer (below).

## Mistakes, and what is said

- The last line is a `<-` or a `let`: the block has no value yet.
- A step finds something and the line does not name it: write `_ <- …`.
- Steps of two types, such as a `Result` among tasks: which line differs from those above. A `Result` becomes a task with
  `Task.fromResult`.
- `name = value` without `let`: write `let`.
- `<-` outside a `do`.

## What it does not solve

- A loop of many steps written with `do` uses the stack as `andThen` does. It is no loop.
- A `let` before the first `<-` is computed when the block is made, not when the task runs, as a `let` above a task is.

## How it is made

The parser makes a block of lines, and names (`nuni_canon`) turn it into calls of `andThen` and functions, noted in
`Hir::do_lines`. Types check it line by line from the top, for the sake of the messages; nothing after them knows of it.
`tests/host/Steps.nuni` and the same program with its `andThen`s written out give the same C, but for names.

`Task.andThen` and those of the decoders are in `Host`, as an instance stands where its type is. The shape of
`Host.chainTasks` matters: with the small function `beginTask` written out in it, `tests/host/Cells.nuni` became 10 MB of C
instead of 2.4.

## What it gave

- `programs/links`, its `Main.nuni`: 235 lines instead of 248, 7 functions without a name instead of 20, and none of its 11
  `andThen`s left.
- `Infer/` of the front end in nuni, written again with it: of the 86 lines that began at column 33 or later 19 are
  left, and the text is 2 % shorter in 3 % more lines. But a step of a type of its own is a function that has to be
  made, where a call of an alias is only a call: 11 % more instructions and 7 % more time for the whole front end. The compiler could do without that
  function: a definition that gives a function in a type of one constructor would take that function's parameters too.
  Until then `Infer/` stays as it was.
- The names of the front end use it with `Result` in six places.
