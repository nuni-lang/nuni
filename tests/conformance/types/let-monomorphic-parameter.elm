-- nuni-test: types.let
-- expect: reject types
-- expect-region: 9:14-9:17
module Main exposing (..)


f z =
    let
        g =
            z
    in
    ( g 1, g "a" )
