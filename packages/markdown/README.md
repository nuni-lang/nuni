# nuni/markdown

Reads [CommonMark](https://commonmark.org) 0.31.2, with the tables and the `~~struck~~` text of GitHub, in [nuni](https://github.com/nuni-lang/nuni).

```sh
nuni add github.com/nuni-lang/markdown
nuni add github.com/nuni-lang/html          # for `Html`, if the program names it
```

```nuni
module Main exposing (main)

import Html
import Markdown


main : String
main =
    Markdown.parse "# Tea\n\nIt is *hot*."
        |> Markdown.safe
        |> Markdown.toHtml
        |> List.map Html.toString
        |> String.join "\n"
```

`parse` gives a tree that can be changed before it is written. HTML in the text is kept unless it goes through `safe`, which belongs to
every text that somebody else wrote. It passes all examples of the specification.

All of it: `nuni doc Markdown`.

## Where it is made

This repository is written from [`packages/markdown`](https://github.com/nuni-lang/nuni/tree/master/packages/markdown) of nuni, where its issues and
changes belong. nuni is an alpha version, so both may change.

`tests/commonmark.json` has the examples of the specification, under [CC BY-SA 4.0](tests/commonmark-LICENSE). It is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you like.
