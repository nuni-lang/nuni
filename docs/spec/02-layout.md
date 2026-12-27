# 2. Layout

There are no layout keywords: indentation alone delimits declarations, `case` branches and
`let` definitions. The rules compare columns (chapter 1, `lex.whitespace.cr-column`) with an
*indent*, a column the parser carries.

<a id="layout.column.long"></a>
**[layout.column.long]** Columns do not wrap: a line may be as long as its file.

<a id="layout.top-level"></a>
**[layout.top-level]** Every top-level item (the header, an import, a declaration) starts at
column 1, and every other token of it is at a column greater than 1. A token at column 1 ends
the item before it.

<a id="layout.indent"></a>
**[layout.indent]** Inside an item, a token *continues* the construct it is in when its column is
greater than the current indent and greater than 1. The indent is 0 at the top level and
changes only in `case` and `let`.

<a id="layout.case"></a>
**[layout.case]** In `case e of`, the first branch's pattern sets the indent to its own column,
and every later branch must start at exactly that column; a branch's other tokens are past it.
A token at that column that does not start a pattern, or any token left of it, ends the `case`.

<a id="layout.let"></a>
**[layout.let]** The first definition of a `let` must be right of the `let` keyword itself. Its
column becomes the indent: every later definition starts at exactly that column, and `in` may
be anywhere right of the enclosing indent.

```text
x =
    let
        a = 1
        b = 2      -- aligned with a
    in
    a + b


y = let a = 1
        b = 2 in a + b


z =
    if x == 3 then let
        a = 1          -- an error: left of its `let`
    in a else 0
```

<a id="layout.do"></a>
**[layout.do]** In `do`, the first line's column becomes the indent, and every later line starts
at exactly that column. `then`, `else`, `of`, `in`, `,`, `)`, `]` and `}` start no line: at that
column they continue the line before them, as does the expression after such an `in`.

<a id="layout.block"></a>
**[layout.block]** The branches of `case e of`, the definitions of `let`, the lines of `do`
and the methods after a class's or an instance's `where` are the items of a block, and all
follow one rule. The first item's first token must continue the enclosing
construct (`layout.indent`); its column becomes the indent. Every later item starts at exactly
that column, and an item's other tokens are past it. A token at that column that does not start
an item (a pattern, or a definition), or any token left of it, ends the block and restores the
enclosing indent; so `in`, which follows a `let`'s block, may be anywhere right of the enclosing
indent. Where the keyword itself stands plays a part only for `let` (`layout.let`): `of`, `do` and
`where` may sit right of their items.
