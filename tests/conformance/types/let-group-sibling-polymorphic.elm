-- nuni-test: types.let.annotation
-- expect: accept
-- expect-type: f : t0 -> (number1, elm/core:Char.Char)
-- expect-resolved: f = ;
module Main exposing (..)


f n =
    let
        g : a -> a
        g x =
            h x

        h y =
            g y
    in
    ( h 1, h 'c' )
