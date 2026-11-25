-- nuni-test: types.case
-- expect: accept
module Main exposing (..)


f : Maybe a -> Int
f m =
    case m of
        _ ->
            1


g : Int -> Int
g n =
    case n of
        x ->
            x
