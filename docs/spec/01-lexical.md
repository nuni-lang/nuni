# 1. Lexical structure

A source file is a sequence of bytes. It is divided into tokens; every byte belongs to
exactly one token, so a source file can always be reproduced from its tokens. Whitespace,
newlines and comments are tokens too (*trivia*); the grammar does not mention them.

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
newline). Invalid UTF-8 inside comments is not yet specified.

## 1.3 Number literals

<a id="lex.literal.number-class"></a>
**[lex.literal.number-class]** An integer literal (decimal digits, or `0x` followed by
hexadecimal digits) has the constrained type `number`: it can be used as an `Int` or as a
`Float`. A literal with a fraction or an exponent is a `Float`.

$$
\frac{n \text{ is an integer literal}}{\Gamma \vdash n : \mathit{number}}
\qquad
\frac{f \text{ is a float literal}}{\Gamma \vdash f : \mathtt{Float}}
$$
