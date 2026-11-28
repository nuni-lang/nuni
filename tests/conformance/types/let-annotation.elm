-- nuni-test: types.let.annotation
-- expect: accept
-- expect-type: x : (number0, elm/core:String.String)
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        f : a -> a
        f y =
            y
    in
    ( f 1, f "s" )
