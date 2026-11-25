-- nuni-test: types.pattern.ctor
-- expect: accept
module Main exposing (..)


type T a
    = T a Int
    | U


f t =
    case t of
        T x 1 ->
            x

        T x _ ->
            x

        U ->
            'c'
