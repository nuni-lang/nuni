-- nuni-test: types.let
-- expect: accept
-- expect-type: x : elm/core:List.List number0
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        y =
            1

        z =
            [ y, 2 ]
    in
    z
