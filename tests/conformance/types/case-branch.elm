-- nuni-test: types.case
-- expect: reject types
module Main exposing (..)


f : Int -> String
f n =
    case n of
        x ->
            x
