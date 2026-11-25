-- nuni-test: types.let
-- expect: accept
module Main exposing (..)


x =
    let
        y =
            1

        z =
            [ y, 2 ]
    in
    z
