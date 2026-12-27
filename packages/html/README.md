# nuni/html

Pages as values, written as in Elm, and a reader of HTML that does what browsers do, in [nuni](https://github.com/nuni-lang/nuni).

```sh
nuni add github.com/nuni-lang/html
```

```nuni
module Main exposing (main)

import Html exposing (Html, text)
import Html.Attributes as Attr


main : String
main =
    Html.toString (comments [ { author = "Ana", words = "1 < 2" } ])


comments : List { author : String, words : String } -> Html
comments all =
    Html.ul [ Attr.class "comments" ]
        (List.map (\{ author, words } -> Html.li [] [ Html.b [] [ text author ], text (": " ++ words) ]) all)
```

All text is escaped, so what a visitor wrote stays text. `Html.Parser` reads any HTML into the tree that browsers make of it, and finds
elements in it.

All of it: `nuni doc Html`, `nuni doc Html.Attributes` and `nuni doc Html.Parser`.

## Where it is made

This repository is written from [`packages/html`](https://github.com/nuni-lang/nuni/tree/master/packages/html) of nuni, where its issues and
changes belong. nuni is an alpha version, so both may change.

The cases in `tests/browsers` are from [html5lib-tests](https://github.com/html5lib/html5lib-tests), under their own licence. It is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you like.
