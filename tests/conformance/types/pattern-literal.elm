-- nuni-test: types.pattern.literal
-- expect: accept
module Main exposing (..)


f n =
    case n of
        1 ->
            "one"

        _ ->
            "many"


g c =
    case c of
        'a' ->
            "x"

        _ ->
            "y"
