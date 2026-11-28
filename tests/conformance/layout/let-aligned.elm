-- nuni-test: layout.let, layout.indent
-- expect: accept
-- expect-type: x : elm/core:Basics.Int
-- expect-resolved: x = elm/core:Basics.add ; elm/core:Basics.add(elm/core:Basics.add(_,_),_)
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
