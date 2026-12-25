-- nuni-test: types.let.annotation
-- expect: accept
-- expect-type: f : t0 -> elm/core:List.List t0
-- expect-resolved: f = ;
module Main exposing (..)


f : a -> List a
f x =
    let
        g : a -> List a
        g y =
            [ y, x ]
    in
    g x
