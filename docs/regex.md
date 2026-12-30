# Regex

The package `nuni/regex`, agreed on with Codex and built on 2026-12-29: finding and replacing text by a pattern, as `elm/regex`, RE2 and Go's `regexp` do. It reads its patterns with [`parser`](parser.md).

```nuni
version : Regex
version =
    Regex.mustCompile "v(\\d+)\\.(\\d+)"


release : String -> Maybe ( Int, Int )
release line =
    case Regex.first version line |> Maybe.map Regex.groups of
        Just [ Just major, Just minor ] ->
            Maybe.map2 Tuple.pair (String.toInt major) (String.toInt minor)

        _ ->
            Nothing


hideAddresses : String -> String
hideAddresses =
    Regex.replace (Regex.mustCompile "[\\w.]+@[\\w.]+") (\_ -> "(hidden)")


-- What a user typed is another matter: that can be wrong.
search : String -> List String -> Result String (List String)
search pattern lines =
    Regex.fromString pattern
        |> Result.mapError Regex.errorToString
        |> Result.map (\regex -> List.filter (Regex.contains regex) lines)
```

`search "a(b" lines` is ``Err "line 1, column 4: expected `|` or `)`"``, or what the parser finds best to say there.

## All of it

```nuni
type Regex                                             -- with Eq: the same pattern, letter by letter

mustCompile : String -> Regex                          -- for a pattern in the program: a wrong one stops it
fromString : String -> Result Error Regex              -- for any other
toString : Regex -> String                             -- the pattern
escape : String -> String                              -- a pattern for just this text

type Error
errorParts : Error -> { line : Int, column : Int, reason : String }
errorToString : Error -> String

-- questions
matches : Regex -> String -> Bool                      -- all of the text
contains : Regex -> String -> Bool                     -- somewhere in it

-- what was found
first : Regex -> String -> Maybe Match
all : Regex -> String -> List Match                    -- from left to right, none over another
stream : Regex -> String -> Stream x Match             -- the same, one at a time
type Match
text : Match -> String
groups : Match -> List (Maybe String)                  -- `Nothing` for one that took no part
named : String -> Match -> Maybe String                -- (?<year>\d+)

-- changing a text
replace : Regex -> (Match -> String) -> String -> String
split : Regex -> String -> List String
```

## The method

Not one of our own: Ken Thompson, _Regular Expression Search Algorithm_ (1968), with Rob Pike's way to keep the groups, as Russ Cox wrote it down in _Regular Expression Matching Can Be Simple And Fast_ and the
articles after it (2007 to 2012). RE2, Go and Rust do it so.

The pattern becomes a machine, and all its states are followed at once. Perl, Python, JavaScript and Java try one way and go back for the next, so `(a+)+$` can take longer than anybody waits on 40 characters. Here one
search takes at most the size of the machine times the length of the text, whoever wrote the pattern.

1. `parser` reads the pattern, which becomes a program for Pike's machine. That gives every answer, and is built first.
2. If few states are enough, all combinations of them are made into a table when the pattern is read, and a search reads one number from it for each character of ASCII. That answers `contains`, and where a match ends.
   It begins where nothing was under way for the last time, which a second run from there confirms; if not, the machine looks from there. So no second table is needed, backwards, as in RE2. The groups are for the machine, and only if somebody asks for them. It is only for speed, and nobody can tell which of them ran.
3. What has to begin with a fixed text is looked for with `Bytes.indexOf`, many bytes at once.

RE2 and Rust make their tables during the search. That needs memory that changes, which a value in nuni is not. A table made at the beginning is a value like any other, and all cores can use it. It can get very large for a
short pattern (`[ab]*a[ab]{20}$` needs two million states), so making one is given up early.

Measured: about 480 MB/s with the table, and 10 to 35 MB/s without it, or far less if much of a large pattern is under way at once. Reading a pattern takes 0.06 to 2 ms, most of it for the table.

## How it behaves

- **Which match:** the one that begins first. Of those, the one that goes the preferred way at each choice: the first alternative before the second, `a*` once more before going on, `a*?` going on first. `a|ab` finds `a` in `"ab"`.
- **`matches` is for all of the text**, and looks for a way that gets there: `a|ab` matches `"ab"`. To forget `^` or `$` when something is to be valid is the usual mistake, and often one that opens a door.
- **Groups** are numbered from 1 by where they open, also those with names. One that took part several times has what it found last, also if a later round went past it: `(a(b)?)+` in `"aba"` gives `a` and `b`. `Just ""` is a group that found
  nothing, `Nothing` one that took no part. `named` is `Nothing` for a name that is not there. No name comes twice.
- **An empty match** is one, but not right after another match. After one, the search goes on behind the next character.
- **`split` gives what is between the matches**, also if it is empty, so there is always one piece more than there are matches. `replace` calls its function once for each match, in their order, and never looks at what that gave.

  | Pattern | Text | `all` | `split` |
  |---|---|---|---|
  | `x*` | `axb` | `""` `"x"` `""` | `""` `"a"` `"b"` `""` |
  | nothing | `é😀` | `""` `""` `""` | `""` `"é"` `"😀"` `""` |
  | `,` | `,a,,` | `","` `","` `","` | `""` `"a"` `""` `""` |

- **No pattern and no text ends the program**, but a wrong `mustCompile`. One search takes time in proportion to the text. **`all`, `stream`, `replace` and `split` search again after each match**, and a few patterns look far ahead each time and then
  take little: `a.*b|a` in a million `a`s takes that squared. RE2, Go and Rust have that too.
- **What becomes too large is an error:** a pattern of more than 64 KiB, 128 groups, a number over 1,000 in `{}`, brackets more than 128 deep, or a machine of more than 65,536 steps, such as for `((a{1000}){1000}){1000}`.
- **A character is a `Char`**, so `.` takes `é` and `😀` whole. No match begins or ends inside of one. An `é` made of two characters is two.
- **`\d` is `[0-9]`, `\w` is `[A-Za-z0-9_]`, `\s` is space, `\t`, `\n`, `\f` and `\r`**, also with `(?i)`. `\b` is where only one side is a `\w`.
- **`(?i)`** takes what Unicode folds to the same character: `Σ` matches `σ` and `ς`. `ß` does not match `ss`, as that is two.
- **`^` and `$` are the start and the end of the text**, and with `(?m)` also behind and before each `\n`. `\r` is a character like others: `(?m)^a\r?$`. `$` is not also before a last `\n`, as it is in Perl and Python.
- **Two matches are equal** if text, place, groups and names are.

## The patterns

| | |
|---|---|
| `abc` `.` `\.` `\n` `\r` `\t` `\f` `\x{1F600}` | characters; `.` is all but `\n` |
| `[a-z_]` `[^"]` `\d` `\w` `\s` `\D` `\W` `\S` | one of a set |
| `ab` `a\|b` `(a)` `(?:a)` `(?<name>a)` `(?P<name>a)` | one after the other, a choice, groups |
| `a*` `a+` `a?` `a{3}` `a{2,}` `a{2,5}` | how often; with `?` behind it as little as possible |
| `^` `$` `\b` `\B` | places |
| `(?i)` `(?m)` `(?s)` `(?i:a)` `(?im-s:a)` | not caring about case, lines, and `.` also for `\n`; to the end of the group, or in this one |

A pattern, a group and an alternative may be empty. In `[…]`, a `]` right at the start and a `-` at the start or the end are themselves. An escape is for a sign that is no letter or number, or one of those above.

What this does not know is an error, and never read as something else: `\1`, `(?=a)`, `a**`, `a{2`, and `&&`, `--`, `~~` or `[` within `[…]`, so that each can get a meaning later. Going back to a group (`\1`) cannot be done with the guarantee. Looking ahead
could, with much more machinery. RE2, Go and Rust have neither.

## Decided against

- **`fromString` alone.** Then a pattern in the program needs `Result.withDefault` with something, and a mistake in it is never seen. A value is computed before `main`, so a wrong one that `main` needs is found the first time the program or
  a test runs, with the place in the pattern. A mistake of the program stops it, as [freeze.md](freeze.md) has it.
- **A pattern put together from functions** instead of a text. That is `parser`.
- **`literal` as the name for that.** `Regex.literal "a.b"` looks as if it found just this text. `mustCompile` is what Go calls it.
- **`$1` in `replace`.** The function has the groups, and a text with `$` in it is then only a text.
- **`index` in a match, as in Elm.** Characters have to be counted for it each time. A place can be added, as `Match` is closed and has it inside.

## Not now

Places of a match, at most so many matches, all of Unicode's classes (`\p{L}`), `(?x)`, several patterns at once, a stream in place of the `String`, where a match can go from one piece into the next: each can be added.

## How it is tested

- Small patterns, all of them up to some size, on all short texts of a few characters, against a second matcher that tries every way and is too simple to be wrong: what matched, where, and the groups.
- Random patterns against `regex` of Rust, with its ASCII classes, and the collections of RE2, Go and Rust where the syntax is the same.
- Each way to search against Pike's machine, and at the sizes where one is given up for another.
- Laws: `escape`, one piece more than matches, `first` as the head of `all`.
- Each limit just below and above, and patterns that make others hang, by the number of steps and not only by the clock.
- The speed beside Rust's `regex`, also for short texts and for reading the pattern.
