# More patterns

Approved by the owner and built on 2026-12-28, in the compiler in nuni, whose own code uses it and is 851 lines shorter. Codex has reviewed it, and its remarks are in it. The owner wants pattern matching to be one of the best things about nuni, and the compiler itself to use all of it.

What is there already: constructors, tuples, lists, records by their fields, numbers, characters and texts, in each other as deep as one likes, and `as`. Each `case` is
checked: no value is forgotten, and no branch is for nothing. All that is proposed here keeps that check, and no program that is right today changes.

How often our own code would have used it (279 files of the compiler, the library and the packages, 6,902 branches):

| | Places |
| --- | --- |
| Neighbouring branches with the same body | 258 |
| `if` in a branch, whose `else` repeats the last branch | 84 |
| `case` on a field of a record, alone or in a tuple | 155 |
| `String.startsWith "…"`, with what is behind it taken soon after | 41 of 125 |

The examples are in the syntax that is proposed, so no compiler has checked them yet.

## 1. Several patterns for one branch

```nuni
area shape =
    case shape of
        Circle size | Square size ->
            size * size

        Dot ->
            0
```

- It means the same as the branch written once for each pattern, from left to right. The code is there once.
- Each of them binds the same names, with the same types. Which is which goes by the name, and not by the place.
- They can stand inside of others, in parentheses: `Just (1 | 2 | 3)`, `( Get | Head, [ "users" ] )`.
- `as` is closer than `|`. The name of all of them is `(Circle _ | Square _) as round`.
- One that never matches is a mistake at its own place, as a branch is today. Inside of another pattern that is only so if it matches nothing in any combination with the others around it.
- A parameter can have them too, if they leave nothing out: `\(Ok x | Err x) -> x`.
- `|` separates constructors where a type is declared, and here it means the same: this one or that one.

In several lines, as somebody writes it:

```nuni
        Circle size
            | Square size
            | Hexagon size ->
            size * size
```

A line that begins with `|`, or with the `if` of a condition, is further right than where the branch begins. Otherwise it would be the next branch, and the message says to move it.

What binds how closely, the closest first: a constructor with its arguments, `++`, `::`, `as`, `|`, and the condition is for all of it. So it is `Just ("a" ++ rest)`, and `"a" ++ rest as whole` names all of the text.

## 2. Conditions

```nuni
grade points =
    case points of
        n if n >= 90 ->
            "A"

        n if n >= 75 ->
            "B"

        _ ->
            "C"
```

- After the pattern, `if` and an expression that is a `Bool`. The names of the pattern are known in it.
- If it is `False`, the next branch is tried. That is what an `if` in the branch cannot do.

A condition can also take something apart, and there can be several, with commas:

```nuni
respond request =
    case Http.segments request of
        [ "users", id ] if Just number <- String.toInt id, number > 0 ->
            user number

        _ ->
            Task.succeed (Http.status 404)
```

- `pattern <- expression` holds if the pattern matches, and its names are known in what follows, and in the branch. That is no step of a `do`: nothing is waited for.
- They are asked from left to right, each at most once for a pattern that matched, and none after the first that does not hold.
- A branch with a condition counts as if it might not match. So `case` still needs others for all values, and a branch behind it is not for nothing.
- With several patterns, the condition belongs to the whole branch, and is asked for each that matches, as the rule in 1 says. With `( Just x, _ ) | ( _, Just x ) if x > 0`, the value `( Just -1, Just 2 )` gives 2.
- Only branches of a `case` have it: a parameter or a `let` has no next one.

## 3. Fields with patterns

```nuni
respond request =
    case request of
        { method = Get, path = "/health" } ->
            Task.succeed (Http.text "ok")

        { method = Get | Head, path } ->
            page path

        _ ->
            Task.succeed (Http.status 405)
```

- `{ path = pattern }` goes with `{ path }`, as `{ path = value }` goes with `{ path }` where a record is made. `{ path }` is short for `{ path = path }`.
- So a field can get another name, which matters as nothing may be shadowed: `{ version = found }`.
- Fields that are not named do not matter, as today. The same field twice is a mistake.
- A field can have the name of a word of the language with a pattern, `{ if = x }`, and not alone.
- What is missing is told with the fields that matter: behind `{ a = True }` and `{ b = False }`, that is `{ a = False, b = True }`.

## 4. The beginning of a text

```nuni
command line =
    case line of
        "add " ++ name ->
            Add name

        "remove " ++ name ->
            Remove name

        _ ->
            Unknown line
```

- A text in quotes, `++`, and a name or `_` for all that is behind it. Only the beginning can be given: with two unknown parts, nobody could say where one ends.
- `"a" ++ rest` matches what `String.startsWith "a"` says, and `rest` is `String.dropLeft` of its length.
- For the check, `"ab" ++ _` is for nothing behind `"a" ++ _`, and `"abc"` as well. `"" ++ _` matches every text.

## 5. Negative numbers

`-1` in a pattern, the `-` touching the number, also as an argument: `Just -1`. Between two of them `|` has a space on each side, as `|-` could be an operator.

## Left out

- **Ranges** as `'a'..'z'`: 6 places in our code, and a condition says it.
- **`Float`**: two that look the same may not be the same.
- **The end of a list or of a text**: it hides that a list is walked to its end.

## What it costs a program

Nothing that is not written. All of it becomes the same questions that a `case` is made of today (`Term.Decide`): a pattern with `|` is several rows of one branch, which goes to code that is there once; a
condition is a question of its own, and `False` goes on with the rows behind it. At the same time a `case` on many texts should stop asking one after the other.

What is hard is not the syntax but three things. A branch whose condition fails has to go on with the rows that are left, and today a row that matches is the end. Patterns with `|` inside of others must not be written out
in all their combinations, which can be a great many. And the check has to see texts by their beginnings: behind `( "a" ++ _, True )` and `( "ab", False )`, `( "ab", _ )` is for nothing and `( "ab" ++ _, _ )` is not.

## How it gets there

1. The specification: grammar, names, types, patterns, evaluation, formatting, and new messages with their page.
2. In this order: negative numbers and fields, several patterns, conditions, beginnings of texts. Each is held against a simple interpreter that tries one branch after the other.
   In the new compiler that is: `Syntax`, `Format`, `Meaning.Resolve`, `Meaning.Infer`, `Meaning.Exhaustive` and `Cover`, `Term.Decide`, `Term.Evaluate`, the editor. Each part with its cases in `tests/cases`, and the random programs write all of them.
3. The compiler's own code uses them, where they make it shorter and as clear. That needs a compiler that knows them, so one is kept that was built just before.
4. `tree-sitter-nuni`, then `zed-nuni`.

The compiler in Rust stays as it is, so from step 3 on it cannot build the new one any more. The last commit that it can build is `61f57fe` in `compiler`: from there, each compiler is built by the one before. The library
and the packages use the new patterns only after the switch, as the released nuni has to read them until then.
