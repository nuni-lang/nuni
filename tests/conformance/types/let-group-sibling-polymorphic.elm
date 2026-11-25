-- nuni-test: types.let.annotation
-- expect: accept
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
