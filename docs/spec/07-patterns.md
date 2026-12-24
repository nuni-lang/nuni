# 7. Patterns

After a module is typed, every pattern match is checked: a `case` must handle every value of
its scrutinee's type, with no branch that only earlier branches' values reach; a function's or
lambda's parameter and a `let` destructuring must match every value (elm 0.19.1
`compiler/src/Nitpick/PatternMatches.hs`, after Maranget's "Warnings for pattern matching").
Such an error rejects the module in the Patterns phase. A module that has a Names or Types
error is rejected there, so its patterns' errors are never its verdict.

## Shapes

<a id="patterns.shape"></a>
**[patterns.shape]** For this check a pattern is a *constructor* applied to argument patterns,
or *anything*:

| Pattern | Is |
|---|---|
| a variable, `_`, a record pattern `{ x, y }` | anything |
| `p as x` | `p` |
| `()` | the one constructor of `()` |
| `( a, b )`, `( a, b, c )` | the one constructor of its tuple type, applied to the parts |
| `[]`, `h :: t` | the two constructors of `List`; `[ a, b ]` is `a :: b :: []` |
| `C p…` | constructor `C` of its union type, local or imported (`True` and `False` of `Bool`) |
| a literal | one of infinitely many constructors of its type (patterns.literal) |

A set of patterns is *exhaustive* when every value of the type matches one of them. A union's
constructors are those its declaration lists, whatever the importing module may name.

<a id="patterns.literal"></a>
**[patterns.literal]** `Int`, `Char` and `String` literal patterns stand for one value each,
so a set of them is never exhaustive without a pattern matching anything. Two `Int` literals
are the same pattern when they have the same 64-bit value (`16` and `0x10`). Two `Char` or
`String` literals are the same pattern when their texts are the same as elm 0.19.1's parser
keeps them, not when their values are: escapes stay as written, except that `\u{…}` becomes
`\u` and four upper-case hex digits (two such escapes, a UTF-16 surrogate pair, from 0xFFFF
on), a `'` in a string and a `"` in a char gain a backslash, and a raw newline or carriage
return in a `"""` string becomes `\n` or `\r`. So `"it's"` and `"it\'s"` are one pattern,
and `'A'` and `'\u{0041}'` are two (an Elm accident, logged in `docs/elm-legacy-decisions.md`).

## Checks

<a id="patterns.case"></a>
**[patterns.case]** In `case e of p₁ -> e₁ … pₙ -> eₙ`, each branch's pattern `pᵢ` MUST match
some value that no earlier pattern matches; the first that does not is reported (REDUNDANT
PATTERN, at `pᵢ`), and then nothing else about the `case`. Otherwise the patterns MUST be
exhaustive (MISSING PATTERNS, at the whole `case`).

<a id="patterns.argument"></a>
**[patterns.argument]** Each parameter pattern of a top-level or `let` function and of a lambda
MUST be exhaustive on its own (UNSAFE PATTERN, at the pattern).

<a id="patterns.destructure"></a>
**[patterns.destructure]** The pattern of a `let` destructuring `p = e` MUST be exhaustive
(UNSAFE PATTERN, at `p`).

A module's diagnostics, pattern errors among them, are listed by position. elm 0.19.1 lists its
pattern errors in its own order instead (definitions in dependency order, a `case`'s
scrutinee before the `case`, a record's fields by name), so the error it shows first can be
another one (logged in `docs/elm-legacy-decisions.md`).

## Missing values (informative)

A MISSING PATTERNS or UNSAFE PATTERN error lists values the patterns miss, in Elm's pattern
syntax and order: a column of literals or of anything misses `_`; a column lacking some
constructors misses each of those, with anything as arguments, in declaration order (the
present constructors are not explored, so `case m of Just True -> …` misses `Nothing` only);
a column with every constructor misses what each constructor's arguments miss. elmx lists at
most four. A list prints as `_ :: _`, and a finite one as Elm prints it, its entries reversed
and unspaced (`[_,B _]`).

When a module has a Names or Types error, elmx still checks the patterns no error touches: a
pattern group is skipped when a pattern in it failed to resolve, names a constructor of a union
whose declaration has an error, or has a type that holds an error, so no pattern error follows
from another error.
