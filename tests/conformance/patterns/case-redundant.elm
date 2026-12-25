-- elmx-test: patterns.case
-- expect: reject patterns
-- expect-region: 18:9-18:14
module Main exposing (..)


type Color
    = Red
    | Green
    | Blue


name c =
    case c of
        Red ->
            "red"

        _ ->
            "other"

        Green ->
            "green"
