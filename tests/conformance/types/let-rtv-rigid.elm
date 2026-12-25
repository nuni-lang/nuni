-- elmx-test: types.let.annotation
-- expect: reject types
-- expect-region: 12:15-12:16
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
