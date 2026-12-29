# Reading HTML

Proposed and built on 2026-12-27, in the package [`html`](https://github.com/nuni-lang/html). The tree builder passes 1,955 of the 1,959 browser cases without scripting. The other four expect the selected option to be copied into `selectedcontent`, which the package omits. The tokenizer passes 7,042 UTF-8 cases. These comparisons check the resulting trees and tokens. They do not check parse error positions.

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

page : String -> Node                          -- the html element, with a head and a body or frameset
fragment : String -> List Node                 -- a part read in a template context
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

The reader handles omitted end tags, misplaced table content, `<b><i></b></i>` and SVG. The tree cases in `tests/browsers` exercise the internal tree, including namespaces and the doctype. The public `Node` omits both, and represents processing instructions as comments. A page is read with scripting disabled.

`toHtml` can change the tree on another read. For example, the obsolete `plaintext` element treats every closing tag after it as text.

**Selectors are functions, not CSS in a text.** `select "main > article.story"` is shorter, and can be copied from a browser. But a mistake in it is
found only when it runs, and then every use needs an answer to it. Functions cannot be wrong, and can be named and put together. A function that reads
CSS can come later and give the same `Selector`.

**All at once, not as a stream.** The standard lets later parts of a page change earlier ones, so its tree is there at the end.

**Text made to do harm.** What is open is at most 512 deep, as in browsers, and at most 100 formatting elements go on in the next block. Without that some
kilobytes could take gigabytes or minutes. The rest takes time in proportion to the text ([numbers](perf-log.md)).

Left out: making a stranger's HTML safe to show (`sanitize`), which needs a list of what is allowed and is a design of its own.
