-- elmx-test: types.pattern.ctor
-- expect: accept
-- expect-type: f : app:Main.T elm/core:Char.Char -> elm/core:Char.Char
-- expect-resolved: f = ;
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
