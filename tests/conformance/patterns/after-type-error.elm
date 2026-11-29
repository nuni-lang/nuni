-- nuni-test: patterns.case
-- expect: reject types
-- expect-region: 7:17-7:20
module Main exposing (..)


f m =
    case m of
        Just _ ->
            1 + "a"
