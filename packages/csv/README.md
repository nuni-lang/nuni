# nuni/csv

Reads and writes tables as text, such as those that spreadsheets and databases export, in [nuni](https://github.com/nuni-lang/nuni).

```sh
nuni add github.com/nuni-lang/csv
```

```nuni
module Main exposing (main)

import Csv


type alias Product =
    { name : String, unitPrice : Float, note : Maybe String }


main : String
main =
    case Csv.decode "Name,Unit Price,Note\nTea,2.5,\n\"Cake, big\",12,new\n" of
        Ok products ->
            String.join "\n" (List.map line products)

        Err error ->
            Csv.errorToString error


line : Product -> String
line product =
    product.name ++ ": " ++ String.fromFloat product.unitPrice
```

The columns are found by the names in the first row, in any order. What may be large is read row by row from a file or a request with
`Csv.records`, and written with `Csv.write`: 54 MB take a quarter of a second and 12 MB of memory.

All of it: `nuni doc Csv`.

## Where it is made

This repository is written from [`packages/csv`](https://github.com/nuni-lang/nuni/tree/master/packages/csv) of nuni, where its issues and
changes belong. nuni is an alpha version, so both may change.

It is under the [MIT licence](LICENSE-MIT) or the [Apache License 2.0](LICENSE-APACHE), as you like.
