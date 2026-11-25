-- nuni-test: types.let.annotation
-- expect: accept
module Main exposing (..)


f : a -> List a
f x =
    let
        g : a -> List a
        g y =
            [ y, x ]
    in
    g x
