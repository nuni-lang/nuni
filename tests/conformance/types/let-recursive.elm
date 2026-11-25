-- nuni-test: types.let
-- expect: accept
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
