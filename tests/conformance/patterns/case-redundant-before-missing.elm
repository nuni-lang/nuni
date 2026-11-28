-- nuni-test: patterns.case
-- expect: reject patterns
-- expect-region: 9:9-9:15
module Main exposing (..)


f m =
    case m of
        Just 1 ->
            1

        Just 1 ->
            2
