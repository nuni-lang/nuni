-- nuni-test: layout.let, layout.indent
-- expect: accept
module Main exposing (..)


x =
    let
        a =
            1

        ( b, c ) =
            ( 2, 3 )

        f : Int -> Int
        f n =
            n
    in
    f a + b + c
