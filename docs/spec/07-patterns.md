# 7. Patterns

After a module is typed, every pattern match is checked: a `case` must handle every value of
its scrutinee's type, with no branch that only earlier branches' values reach; a function's or
lambda's parameter and a `let` destructuring must match every value (after Maranget's "Warnings for pattern matching").
Such an error rejects the module in the Patterns phase. A module that has a Names or Types
error is rejected there, so its patterns' errors are never its verdict.

## Shapes

<a id="patterns.shape"></a>
**[patterns.shape]** For this check a pattern is a *constructor* applied to argument patterns,
or *anything*:

| Pattern | Is |
|---|---|
| a variable, `_` | anything |
| `{ x = p, y }` | the one constructor of its record type, applied to a pattern for each field: `p`, and anything for those without one |
| `p₁ \| … \| pₙ` | each of them: it matches what one of them matches |
| `p as x` | `p` |
| `()` | the one constructor of `()` |
| `( a, b )`, `( a, b, c )` | the one constructor of its tuple type, applied to the parts |
| `[]`, `h :: t` | the two constructors of `List`; `[ a, b ]` is `a :: b :: []` |
| `C p…` | constructor `C` of its union type, local or imported (`True` and `False` of `Bool`) |
| a literal | one of infinitely many constructors of its type (patterns.literal) |
| `"a" ++ x` | each text that begins with `"a"` (patterns.beginning) |

A set of patterns is *exhaustive* when every value of the type matches one of them. A union's
constructors are those its declaration lists, whatever the importing module may name.

<a id="patterns.literal"></a>
**[patterns.literal]** `Int`, `Char` and `String` literal patterns stand for one value each, so a
set of them is never exhaustive without a pattern matching anything. Two `Int` literals are the same
pattern when they have the same 64-bit value (`16` and `0x10`). Two `Char` or `String` literals are
the same pattern when they stand for the same characters, however these are written: `"it's"` and `"it\'s"` are one
pattern, and so are `'A'` and `'\u{0041}'`.

<a id="patterns.beginning"></a>
**[patterns.beginning]** `"a" ++ x` matches every text that begins with the characters of `"a"`, that text itself included. So `"" ++ x`
matches every text. A set of literals and beginnings is exhaustive only if one of them is `"" ++ x` or anything.

## Checks

<a id="patterns.case"></a>
**[patterns.case]** In `case e of p₁ -> e₁ … pₙ -> eₙ`, each branch's pattern `pᵢ` MUST match
some value that no earlier pattern matches; the first that does not is reported (REDUNDANT
PATTERN, at `pᵢ`), and then nothing else about the `case`. Otherwise the patterns MUST be
exhaustive (MISSING PATTERNS, at the whole `case`). A branch with conditions counts as one that may not match: it does not make
any later pattern redundant, and handles no value for exhaustiveness. It is itself redundant as any other.

<a id="patterns.choice"></a>
**[patterns.choice]** In `p₁ | … | pₙ`, wherever it stands, each `pᵢ` MUST match some value, together with what is around it, that neither an earlier
branch without conditions nor, if this branch has no conditions, an earlier one of these matches (REDUNDANT PATTERN, at `pᵢ`).

<a id="patterns.argument"></a>
**[patterns.argument]** Each parameter pattern of a top-level or `let` function and of a lambda
MUST be exhaustive on its own (UNSAFE PATTERN, at the pattern).

<a id="patterns.destructure"></a>
**[patterns.destructure]** The pattern of a `let` destructuring `p = e` MUST be exhaustive
(UNSAFE PATTERN, at `p`).

A module's diagnostics, pattern errors among them, are listed by position.

## Missing values (informative)

A MISSING PATTERNS or UNSAFE PATTERN error lists values the patterns miss, in pattern
syntax: a column of literals or of anything misses `_`; a column lacking some
constructors misses each of those, with anything as arguments, in declaration order (the
present constructors are not explored, so `case m of Just True -> …` misses `Nothing` only);
a column with every constructor misses what each constructor's arguments miss. nuni lists at
most four. A list prints as `_ :: _`, and a finite one with its entries reversed
and unspaced (`[_,B _]`).

When a module has a Names or Types error, nuni still checks the patterns no error touches: a
pattern group is skipped when a pattern in it failed to resolve, names a constructor of a union
whose declaration has an error, or has a type that holds an error, so no pattern error follows
from another error.
