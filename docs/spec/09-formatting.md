# 9. Formatting

`nuni format` edits nuni files in place. A directory selects its `.nuni` files recursively,
skipping hidden files and directories. With no paths, use `src/`, `tests/` and
`benchmarks/` beside the nearest `nuni.toml`. Use `nuni format -` to read standard input and write standard output.

`--check` prints the names that would change, one per line, without editing them. It exits
1 if any would change. In either mode a syntax error leaves that file alone, reports the
error on standard error and gives exit status 1. Other files are still processed. Success
is 0 and wrong usage is 2.

**[format.source]** Only whitespace changes. The syntax tree, token order and spelling,
including every byte of a multiline string, stay the same. Formatting the result again
gives the same bytes. There are no settings and no line length limit.

**[format.spacing]** Separate words and put a space on each side of an operator. Pad lists,
tuples and records. Keep empty forms, grouping parentheses, field access and negation
tight. A space can distinguish subtraction from a negative argument.

```nuni
pair x = ( x, [ 1, 2 ] )


distance p = abs (p.x - p.y)


offset = move -1 .x
```

**[format.lines]** Keep a construct on one line or several as written. An annotation and
its definition make that choice independently. Indent by four spaces. In a multiline
collection, align leading commas and the closing delimiter with the opening delimiter.
In a record update or extensible record type, indent the bar and commas one level.
Keep groups of exposed names and call arguments together. Break before infix operators
except for `<|`, which ends the line introducing its argument. In a chain on several lines that is before those
that bind loosest; one that binds tighter, as `*` beside `+`, begins a line only if it was written at the
beginning of one.

```nuni
points =
    [ ( 1, 2 )
    , ( 3, 4 )
    ]


move point =
    { point
        | x = point.x + 1
        , y = point.y - 1
    }
```

**[format.blocks]** Keep imports together. Separate top-level declarations by two blank
lines, keeping an annotation with its definition. Leave one blank line between case
branches, between local definitions and before `else`. Align `in` and the body with `let`. The lines of a `do` stand
below it, with a blank line between two where there is one or more. In a pattern on several lines each `|` begins a line, further right than the branch, and so does
the `if` before conditions that have a line of their own. Several conditions on several lines have a comma at the beginning of each.

```nuni
label : Maybe Int -> String
label value =
    case value of
        Nothing ->
            "missing"

        Just n ->
            let
                count = abs n
            in
            if count == 1 then
                "one"

            else
                String.fromInt count
```

**[format.comments]** Keep a trailing comment with its token, including a comment after
a comma. A standalone comment can introduce a declaration or sit apart from it.
An uppercase section heading such as `-- BUILDING` between declarations gets three
blank lines before it and two after. A documentation comment sits immediately above
its declaration.

```nuni
{-| The initial count. -}
initial = 0 -- before the first step
```
