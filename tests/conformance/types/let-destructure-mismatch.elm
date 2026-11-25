-- nuni-test: types.let.destructure
-- expect: reject types
module Main exposing (..)


x =
    let
        ( a, b ) =
            1
    in
    a
