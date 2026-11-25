-- nuni-test: types.let.annotation
-- expect: reject types
module Main exposing (..)


f : a -> a
f x =
    let
        g : a -> a
        g y =
            y

        n =
            g 1
    in
    x
