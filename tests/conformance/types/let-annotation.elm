-- nuni-test: types.let.annotation
-- expect: accept
module Main exposing (..)


x =
    let
        f : a -> a
        f y =
            y
    in
    ( f 1, f "s" )
