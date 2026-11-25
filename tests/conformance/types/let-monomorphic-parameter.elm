-- nuni-test: types.let
-- expect: reject types
module Main exposing (..)


f z =
    let
        g =
            z
    in
    ( g 1, g "a" )
