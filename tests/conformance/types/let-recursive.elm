-- elmx-test: types.let
-- expect: accept
-- expect-type: x : (elm/core:Basics.Bool -> number0, t1 -> t2)
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        go n =
            if n then
                go n

            else
                0

        a n =
            b n

        b n =
            a n
    in
    ( go, a )
