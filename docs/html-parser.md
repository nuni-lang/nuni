# Reading HTML

A proposal of 2026-12-27, not built yet. The signatures and the example have been checked by the compiler, with empty functions.

```nuni
import Html.Parser as Parser exposing (childOf, class, tag)


stories : String -> List { title : String, points : Maybe Int }
stories source =
    Parser.page source
        |> Parser.select [ tag "article", class "story", childOf [ tag "main" ] ]
        |> List.map
            (\story ->
                { title = Parser.select [ tag "h2" ] story |> List.map Parser.text |> String.concat
                , points = Parser.select [ class "points" ] story |> List.head |> Maybe.map Parser.text |> Maybe.andThen String.toInt
                }
            )
```

```nuni
-- Html.Parser, in the package nuni/html

type Node
    = Element String (List ( String, String )) (List Node)
    | Text String
    | Comment String

page : String -> Node                          -- the element html, always with a head and a body
fragment : String -> List Node                 -- a part, such as a comment's text
toHtml : Node -> Html                          -- to put it in a page of one's own. It is not made safe by it

text : Node -> String                          -- all text in it
attribute : String -> Node -> Maybe String

select : List Selector -> Node -> List Node    -- all in it to which every one of these applies, in order
tag, class, id, has : String -> Selector       -- `has` an attribute
value : String -> String -> Selector           -- an attribute with that value
inside, childOf : List Selector -> Selector    -- in, or directly in, one like that
```

**Reading never fails.** The standard says what every text means as HTML, wrong or not, and browsers do the same with it. So there is no
`Result`.

**All of the standard, or only what is common?** All: end tags left out, what is out of place in a table, `<b><i></b></i>`, SVG. A parser that does
most of it gives another tree than a browser for some pages, which nobody notices until something is missing. The tests that browsers
use (`html5lib-tests`) say whether it is right. It is a large module, some 2,000 lines, with a table of 2,231 names such as `&eacute;`.

**Selectors are functions, not CSS in a text.** `select "main > article.story"` is shorter, and can be copied from a browser. But a mistake in it is
found only when it runs, and then every use needs an answer to it. Functions cannot be wrong, and can be named and put together. A function that reads
CSS can come later and give the same `Selector`.

**All at once, not as a stream.** The standard lets later parts of a page change earlier ones, so its tree is there at the end.

Left out: making a stranger's HTML safe to show (`sanitize`), which needs a list of what is allowed and is a design of its own.
