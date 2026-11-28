-- nuni-test: types.let
-- expect: reject types
-- expect-region: 9:10-9:13
module Main exposing (..)


x =
    let
        y =
            1
    in
    [ y, "a" ]
