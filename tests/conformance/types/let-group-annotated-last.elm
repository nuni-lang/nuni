-- nuni-test: types.let.annotation
-- expect: accept
-- expect-type: f : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: f = ;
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
