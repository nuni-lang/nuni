# 1. Lexical structure

A source file is a sequence of bytes, which must be valid UTF-8: any other file has one syntax
error, at the first malformed byte. The file is divided into tokens; every byte belongs to exactly
one token, so a source file can always be reproduced from its tokens. Whitespace, newlines and
comments are tokens too (*trivia*); the grammar does not mention them.

## 1.1 Comments

<a id="lex.comment.nested"></a>
**[lex.comment.nested]** A block comment starts with `{-` and ends with the matching `-}`.
Block comments nest: inside a block comment, every `{-` opens a further level that its own
`-}` must close. A block comment that is not closed by the end of the file is a syntax error.

```ebnf
BlockComment ::= "{-" ( BlockComment | ( Char - ( "{-" | "-}" ) ) )* "-}"
LineComment  ::= "--" [^#xA]*
```

Inside a block comment, the first `-}` that does not close a nested comment closes the
comment: `{- a --}` is one complete comment.

A line comment starts with `--` and runs to the end of the line. A block comment that starts
with `{-|` is a documentation comment.

## 1.2 Whitespace

<a id="lex.whitespace.tab-forbidden"></a>
**[lex.whitespace.tab-forbidden]** The tab character (U+0009) MUST NOT appear in whitespace
or inside a block or documentation comment; either is a syntax error. A tab MAY appear inside
a line comment or a string literal, where it is part of the comment or of the string.

Whitespace is made of spaces, carriage returns and newlines.

<a id="lex.whitespace.cr-column"></a>
**[lex.whitespace.cr-column]** For layout (chapter 2), a column counts characters from 1 at
the start of each line. A carriage return in whitespace or inside a multi-line string does not
advance the column; one inside a comment or a single-line string or char literal does.

<a id="lex.comment.any-content"></a>
**[lex.comment.any-content]** A comment may contain any character other than those
`lex.whitespace.tab-forbidden` excludes, including NUL (a line comment ends at the first
newline). Comments, like the rest of the file, must be valid UTF-8.

## 1.3 Number literals

<a id="lex.literal.number-class"></a>
**[lex.literal.number-class]** An integer literal (decimal digits, or `0x` followed by
hexadecimal digits) has any type with an instance of `Num`, such as `Int` or `Float` (types.literal). A literal with a fraction or an exponent is a `Float`.

$$
\frac{n \text{ is an integer literal}}{\Gamma \vdash n : \mathtt{Num}\ a \Rightarrow a}
\qquad
\frac{f \text{ is a float literal}}{\Gamma \vdash f : \mathtt{Float}}
$$

<a id="lex.number.form"></a>
**[lex.number.form]** A number literal is decimal digits with an optional fraction (`.`
followed by at least one digit) and an optional exponent (`e` or `E`, an optional sign, and
at least one digit), or `0x` followed by at least one hexadecimal digit. It is a syntax error
for a literal to have a leading zero (`01`), a dot without a following digit (`1.`), an
exponent without digits (`1e`), `0x` without digits, or to run straight into a name character
(`1x`, `0e5`). Only `x` and `.` may follow a lone `0`.

<a id="lex.number.range"></a>
**[lex.number.range]** A number that its type cannot hold is a syntax error: a decimal one without a fraction or an exponent
above 9223372036854775807, or 9223372036854775808 if it is negated (`-9223372036854775808`, which is one number at every type, and not in
`1 - 9223372036854775808`), and one with either that rounds to an infinity
(`1e400`). The digits of a hexadecimal literal are the 64 bits of an `Int`, so `0xFFFFFFFFFFFFFFFF` is −1; more than 16 digits,
zeros at the start left out, are an error.

```ebnf
Number   ::= Decimal ( "." Digit+ )? Exponent? | "0x" HexDigit+
Decimal  ::= "0" | [1-9] Digit*
Exponent ::= [eE] [+-]? Digit+
```

## 1.4 Names

<a id="lex.name.start"></a>
**[lex.name.start]** A lower name starts with `a`–`z` or a lowercase letter (Unicode category
Ll). An upper name starts with `A`–`Z` or an uppercase or titlecase letter (Lu, Lt). Every
later character is an ASCII letter, a digit `0`–`9`, `_`, or any letter (Lu, Ll, Lt, Lm, Lo);
other characters, such as non-ASCII digits and combining marks, end the name. The categories
are those of Unicode 7.0.0.

<a id="lex.name.underscore"></a>
**[lex.name.underscore]** A name never starts with `_`. A lone `_` is the wildcard; `_`
directly followed by a name character (`_x`, `_1`) is a syntax error wherever it appears.

<a id="lex.name.reserved"></a>
**[lex.name.reserved]** These words build expressions, and are never the names of values: `if then
else case of let in do`. They can be the names of fields: `{ if = 1 }`, `{ in : Int }`, `r.of`, `.then`. All other words
of the grammar, such as `type`, `module`, `import`, `exposing`, `as`, `where`, `class`, `instance`, `deriving`, `alias`
and `infix`, are ordinary names, and mean something only where the grammar has them:

- `type`, `class`, `instance`, `module`, `import` and `deriving` at the start of a declaration, unless `=` or `:`
  follows: `type = 1` and `type : Int` declare a value. A function of such a name needs an annotation (`type : Int -> Int`
  and then `type n = …`) or a lambda;
- `exposing` and `as` after the name of a module;
- `as` after a pattern, so an argument of a constructor cannot have that name (`Just as`), but a parameter or a part of a
  tuple can;
- `where` and `deriving` in a type, so no type variable has these names.

<a id="lex.name.qualified"></a>
**[lex.name.qualified]** A qualified name is one or more upper names each followed by `.`,
then an upper or a lower name, with no space between the parts: `List.map`, `Html.Attributes.class`,
`Maybe.Just`. Only an unqualified name is checked against the reserved words, so `A.if` is a
qualified name (and an unresolved one). A dot after an upper name that no name directly
follows (`Foo.` followed by a space) is a syntax error.

<a id="lex.name.field"></a>
**[lex.name.field]** A `.` directly followed by a lower name or any word, with no space between, names a
field: in record access (`point.x`, where the `.` also directly follows the record) and in an
accessor function (`.x`). So `.if` is the field `if`.

## 1.5 String and character literals

<a id="lex.string.form"></a>
**[lex.string.form]** A string literal is `"…"` on one line or `"""…"""`, which may span lines.
A single-line string that reaches the end of its line, or any string that reaches the end of
the file, is a syntax error.

<a id="lex.string.escape"></a>
**[lex.string.escape]** Inside string and character literals, `\` starts an escape: `\n`,
`\r`, `\t`, `\"`, `\'`, `\\`, or `\u{…}` with 4 to 6 hexadecimal digits naming a character: at
most `10FFFF`, and not one of `D800` to `DFFF`, which are halves of characters in UTF-16. Any other escape is a syntax error.

<a id="lex.char.single"></a>
**[lex.char.single]** A character literal is `'…'` holding exactly one character or escape;
an empty one (`''`) or one holding more than one character (`'ab'`) is a syntax error.

<a id="lex.comment.doc"></a>
**[lex.comment.doc]** A documentation comment, `{-| … -}`, is not whitespace: it may appear
only where the grammar allows it (chapter 3), right before a declaration or after the module
header. Anywhere else, such as inside an expression, it is a syntax error.

## 1.6 Other characters

<a id="lex.whitespace.invalid-character"></a>
**[lex.whitespace.invalid-character]** Outside comments and literals, a character that starts
no token (any character other than a letter, a digit, `_`, an operator character, a quote, the
brackets `( ) [ ] { }`, `,`, `\`, a space, a newline or a carriage return) is a syntax error.

