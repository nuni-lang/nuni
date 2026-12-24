-- elmx-test: types.let.annotation
-- expect: accept
-- expect-type: f : t0 -> (number1, elm/core:Char.Char)
-- expect-resolved: f = ;
-- regress: M4-CP3-R1-B1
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
