# Parser: a proposal

Written on 2026-12-27. Not built. `nuni/parser` would be a package to write a parser for a small language or format of one's own, as `elm/parser` is. The
[formats](parsers.md) that are there do not need it.

```nuni
type Expression
    = Number Float
    | Add Expression Expression

expression : Parser Expression
expression =
    do
        first <- term
        Parser.spaces
        rest <- Parser.many (Parser.symbol "+" |> Parser.andThen (\_ -> term))
        Parser.succeed (List.foldl (\one sum -> Add sum one) first rest)

Parser.run expression "1 + 2"
```

```nuni
run : Parser a -> String -> Result Error a             -- all of the text has to be read

succeed, fail, map, andThen, lazy                      -- `do` works through `Chain`
symbol, keyword : String -> Parser ()                  -- "let" is not in "letter"
int, float : Parser …
takeWhile, takeWhile1 : (Char -> Bool) -> Parser String
spaces, end : Parser ()
oneOf : List (Parser a) -> Parser a
try : Parser a -> Parser a                             -- goes back if it fails
many : Parser a -> Parser (List a)
separated : { by : Parser (), end : Parser () } -> Parser a -> Parser (List a)
position : Parser { line : Int, column : Int }
```

- **`do` in place of `|=` and `|.`.** Elm needs those operators as it has no `do`; here a parser reads like a task.
- **As in Elm, `oneOf` takes the next one only if the one before has read nothing**, unless it is in `try`. So it is fast, and an error is where it happened.
- **One kind of error**, a place and what was expected there (`line 1, column 5: expected a number or "("`), and not Elm's second module with contexts and types of one's own.
- **Speed is the open question.** Each step is a function in a value, which the compiler cannot always see through. A first version has to be measured against a JSON reader
  written by hand before its API is settled.
