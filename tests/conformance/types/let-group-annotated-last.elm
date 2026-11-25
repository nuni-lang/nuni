-- nuni-test: types.let.annotation
-- expect: accept
module Main exposing (..)


f : Int -> Int
f n =
    let
        g : a -> a
        g x =
            (\_ -> h x) (h n)

        h y =
            g y
    in
    g n
