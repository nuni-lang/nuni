-- nuni-test: types.pattern.ctor
-- expect: reject types
module Main exposing (..)


type Box number
    = Box number


f (Box n) =
    n


x =
    case Box 1 of
        Box "a" ->
            1

        _ ->
            2
