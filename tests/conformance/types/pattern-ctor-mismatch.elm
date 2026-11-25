-- nuni-test: types.pattern.ctor
-- expect: reject types
module Main exposing (..)


type T a
    = T a Int
    | U


f t =
    case t of
        T x "a" ->
            x

        _ ->
            1
