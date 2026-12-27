# Formats as packages

Written on 2026-12-27. Each is a package with a repository of its own in [nuni-lang](https://github.com/nuni-lang), in nuni alone. `Bytes.indexOfAny` and `indexOfNone` look at 16 bytes at once for them, so none needs C.

| Package | Modules | Judged by |
| --- | --- | --- |
| `nuni/html` | [`Html`](web-pages.md), [`Html.Parser`](html-parser.md) | the cases browsers share |
| `nuni/csv` | `Csv` | 300 random tables read by Python's `csv` too |
| `nuni/toml` | `Toml`, `Toml.Value` | [toml-test](https://github.com/toml-lang/toml-test) for 1.1, all 711 cases that are UTF-8, and each valid one written and read again |
| `nuni/yaml` | `Yaml`, `Yaml.Value` | the 402 cases of the [YAML test suite](https://github.com/yaml/yaml-test-suite), and Go's `yaml.v3` on random texts and real files |
| `nuni/xml` | `Xml` | expat, on the 2,628 files of the W3C's test suite, also cut into pieces |
| `nuni/markdown` | `Markdown` | the 652 examples of [CommonMark](https://commonmark.org) 0.31.2, GitHub's for tables and `~~struck~~` text, and `cmark` on 260,000 random texts |

What they have in common:

- **Data has `decode` and `encode`,** as `Json` has. The type says what is expected (`Decode`, `Encode`), and an error says where and what:
  `servers[0].host: expected a string, but this is a number`. For a shape no type has there are `toValue` and `fromValue`, and for tables of texts
  `toRows` and `fromRows`.
- **Documents have `parse`,** which gives a tree to look into. For Markdown it never fails.
- **What can be large is a stream.** That is CSV and XML. A file of settings is not, so TOML and YAML have none.
- **No text does harm.** It takes time in proportion to its length, and lists, tables and elements are at most 500 deep in each other, as in JSON.

## CSV

```nuni
total : Path -> Task String Float
total path =
    File.stream path
        |> Stream.mapError File.errorToString
        |> Csv.records ',' Csv.errorToString
        |> Stream.fold (\product sum -> product.unitPrice + sum) 0
```

- `records` and `write` are streams of values, `rows` one of cells; `decode` and `encode` are for small texts with commas.
- A field finds its column by name. `unitPrice` is also `Unit Price` and `unit_price`, as no field can have such a name.
- Writing names the columns, `[ ( "Unit Price", .unitPrice >> String.fromFloat ) ]`, and does not go by `Encode`: a record has no order, and a list in it has no
  cell.
- It takes what others write: any ends of lines, a mark at the start, quotes within a cell. Wrong are only a quote that is not closed and, with names, a row that
  is shorter or longer than the first.

## TOML

`encode` puts tables last, as TOML needs it, and leaves out what is `Nothing`. Comments and the way it was written are lost, so it is for files a program
owns, not for changing one a person wrote. A date is read as `Date`, `Time` or `Instant`, or as a `String`; from a type it is written as a string,
as `Codec` knows no dates.

## YAML

- It is YAML 1.2, where `no` and `1:20` are texts. And the type decides first: a field that is a `String` gets what was written, so `version: 1.10` is `"1.10"`.
- `decodeAll` and `toValues` read a text of many documents, as those for Kubernetes.
- `<<` adds a mapping to another. That is not in 1.2, but files have it.
- A key is a text or a number, and none can be there twice. The tag of a program's own, as `!Ref`, is read over.
- Aliases may stand for about a million values in all, so a few lines cannot become billions.
- `encode` puts what another reader could take for something else in quotes, also `no` and `1:20`, which are not texts in YAML 1.1.
- It is as strict as the suite, but for a `]` or `}` below the key it belongs to, which most programs write and read.

## XML

```nuni
titles : Path -> Task String (List String)
titles path =
    File.stream path
        |> Stream.mapError File.errorToString
        |> Xml.elements "item" Xml.errorToString
        |> Stream.map (Xml.child "title" >> Maybe.map Xml.text >> Maybe.withDefault "")
        |> Stream.toList
```

- `parse` gives the root, `elements` each whole element of a name while the text comes, so a feed or an export of any size takes the memory of one element.
- It is strict, as XML asks for: an error has a line and a column.
- A `<!DOCTYPE …>` is gone over and not read. So there are no entities but the five that XML knows and numbers, a name of another is an error, and
  neither a file on the disk nor an address can be read through a document, nor little text become much.
- Names keep their prefix, as in `dc:creator`; what it stands for is not looked up.
- Only UTF-8 is read.

## Markdown

```nuni
comment : String -> Html
comment source =
    Html.div [] (Markdown.parse source |> Markdown.safe |> Markdown.toHtml)
```

- `safe` is for texts of others: HTML becomes text, and a link to `javascript:` and the like is only its words. It is a step of its own and not part of `toHtml`, as
  one's own documents may have HTML in them.
- The tree is there to be changed: `mapInlines` puts something else in the place of links, images or code, `inlines` lists all of them, `text` gives the words of a
  heading. The site program resolves and checks its links with these.
- Beside CommonMark it has GitHub's tables and struck text, and not its lists of tasks, notes at the foot and addresses without `<` and `>`.
- Emphasis and links more than 100 deep in each other, and quotes and lists more than 200, are text.
