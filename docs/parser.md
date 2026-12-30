# Parser

Built on 2026-12-29 as the package `nuni/parser`, in a repository of its own, after two reviews by Codex: for reading a small language or format of one's own, as
`elm/parser` is. `regex` and `cron` are to read their patterns with it. The [formats](parsers.md) that are there stay as they are, by hand and faster.

```nuni
expression : Parser Expression
expression =
    do
        first <- term
        Parser.loop first
            (\left ->
                Parser.oneOf
                    [ do
                        token "+"
                        right <- term
                        Parser.succeed (Again (Add left right))
                    , Parser.succeed (Done left)
                    ]
            )


term : Parser Expression
term =
    Parser.oneOf
        [ do
            n <- Parser.int
            Parser.spaces
            Parser.succeed (Number n)
        , do
            token "("
            inner <- expression
            token ")"
            Parser.succeed inner
        ]


token : String -> Parser ()
token text =
    do
        Parser.symbol text
        Parser.spaces
```

`Parser.run expression "1 + "` is an error, as `errorToString` writes it: ``line 1, column 5: expected a whole number or `(` ``.

## All of it

```nuni
type Parser a                                          -- with an instance of `Chain`, so `do` works

run : Parser a -> String -> Result Error a             -- all of the text has to be read
type Error
errorParts : Error -> { offset : Offset, line : Int, column : Int, reason : String }
errorToString : Error -> String

-- steps
succeed : a -> Parser a
fail : String -> Parser a
failAt : Offset -> String -> Parser a                  -- at a place before, such as the start of a number
map : (a -> b) -> Parser a -> Parser b
andThen : (a -> Parser b) -> Parser a -> Parser b
lazy : (() -> Parser a) -> Parser a

-- text
symbol : String -> Parser ()
keyword : (Char -> Bool) -> String -> Parser ()        -- "let" is not in "letter": the function says what goes on with a name
char : (Char -> Bool) -> Parser Char
while : (Char -> Bool) -> Parser String                -- none is fine
while1 : (Char -> Bool) -> Parser String               -- at least one
sourceOf : Parser a -> Parser String                   -- the text that it read
spaces : Parser ()                                     -- also tabs and ends of lines
end : Parser ()

-- numbers, without a sign
int : Parser Int
float : Parser Float

-- choices and repetition
oneOf : List (Parser a) -> Parser a
try : Parser a -> Parser a
optional : Parser a -> Parser (Maybe a)
many : Parser a -> Parser (List a)
separated : Parser separator -> Parser a -> Parser (List a)   -- `separated (token ",") value`, also none
loop : state -> (state -> Parser (Step state a)) -> Parser a
type Step state a = Again state | Done a

-- errors and places
expecting : String -> Parser a -> Parser a             -- "expected a name"
type Offset                                            -- with Eq and Ord
offset : Parser Offset                                 -- costs nothing
column : Parser Int                                    -- for languages where indentation counts
position : String -> Offset -> { line : Int, column : Int }
```

## How it behaves

- **`do` in place of `|=` and `|.`.** Elm needs those operators as it has no `do`.
- **`oneOf` takes the next one only if the one before has read nothing**, or is in `try`. So it is fast, and an error is where it happened. `symbol` and `keyword` read all or
  nothing, so `oneOf [ symbol "==", symbol "=" ]` needs no `try`.
- **If nothing of a choice fits, the error is the one furthest in the text**, and names all that could have been there, also what a repetition or something optional just
  before would have taken: ``expected `,` or `]` ``. Once something fits, only what could have been where it ended is kept; of a choice in a choice that failed further on after `try`, that is not known any more. `try` changes whether others may follow, and not
  where the error is. A reason of one's own (`fail`, `failAt`) goes before names at the same place.
- **`expecting` gives a parser one name** in place of its parts if it fails where it begins. What is wrong further in stays as it is, and so does a reason of one's own.
- **One type of error**, and not Elm's second module with contexts and types of one's own. It is closed, so it can tell more later.
- **A repetition has to go on.** If the parser in `many`, a pair in `separated`, or an `Again` of `loop` succeeds without reading anything, that is an error of the grammar,
  which nothing catches.
- **Too deep is an error and not a crash**, and nothing catches that either. What counts is how many parsers call each other, at most 2,000, which was tried against a stack of
  1 MiB in development and release builds, with 13 kinds of recursion; twice that ended the program. The number is not promised. The calculator above goes about 500 brackets deep. So
  a long list is read with `many`, `separated` or `loop`, and not by a parser that calls itself for the rest.
- **`try` can cost much.** `"(" p ")"` or else `"(" p "]"`, with the first in `try`, reads all twice at each level. What both begin with belongs before the choice.
- **A parser may name itself** where that is not needed to make it: in the steps of a `do` after the first, or the function of `andThen` or `loop`. Elsewhere it needs `lazy`, and
  the compiler says so.
- `int` and `float` read ASCII digits; a fraction or an exponent without digits is left. What does not fit is an error at the start of the number.
- Lines and columns begin with 1, a column is a character as in `String.length`, and only `\n` ends a line. `column` takes as long as what is before it in its line.
- An offset is of the text it came from. It is no `Int`, as it counts bytes, while `String.slice` counts characters.

## As tried

- On 600,000 random texts, 33,000 of them right, a JSON grammar made with it takes and refuses the same as `Json.Decode`, but for numbers that are too large, which it did not convert.
- JSON of 9.4 MB to a tree, the best of 7: 0.21 s with alpha.5, and 0.11 s, or 85 MB/s, with the compiler after it. The same grammar with Rust's `nom` 8 takes 0.063 s, `Json.Decode` 0.020 s. Written by hand as functions
  that call each other, with the same errors, it is 0.083 s. Making the text of errors only when it is needed was tried and is no faster.
- `until` looks at many bytes at once, which has to be started each time: it is 20 % slower than `while` for texts of 8 characters, as fast at about 30, and four times as fast at 1,000.

## Not now

Looking ahead, a part of the text by offsets, operators with their precedence, comments, contexts, recovery after an error: each can be added.
