-- nuni-test: types.let
-- expect: reject types
module Main exposing (..)


x =
    let
        y =
            1
    in
    [ y, "a" ]
