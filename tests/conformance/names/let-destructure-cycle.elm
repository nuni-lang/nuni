-- nuni-test: names.cycle
-- expect: reject names
module Main exposing (..)


x =
    let
        ( a, b ) =
            ( b, 1 )
    in
    a
