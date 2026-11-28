-- nuni-test: patterns.case
-- expect: reject types
module Main exposing (..)


f m =
    case m of
        Just _ ->
            1 + "a"
