-- nuni-test: names.shadowing
-- expect: reject names
module Main exposing (..)


f y =
    let
        y =
            1
    in
    y
