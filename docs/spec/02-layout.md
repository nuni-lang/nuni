# 2. Layout

Elm has no layout keywords: indentation alone delimits declarations, `case` branches and
`let` definitions. The rules compare columns (chapter 1, `lex.whitespace.cr-column`) with an
*indent*, a column the parser carries (elm 0.19.1 `Parse/Space.hs`, `Parse/Primitives.hs`).

<a id="layout.column.wrap"></a>
**[layout.column.wrap]** Columns are counted modulo 65,536 (Elm stores them in 16 bits). A token
whose column is 65,537 is at column 1 for every layout rule: on a very long line it can start a
new declaration.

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
**[layout.let]** In `let`, the indent is first the column of the `let` keyword itself: the first
definition must be right of it. That definition's column becomes the indent: every later
definition starts at exactly that column, and `in` may be anywhere right of the enclosing
indent.

```text
x =
    let
        a = 1
        b = 2      -- aligned with a
    in
    a + b
```
