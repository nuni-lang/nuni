-- nuni-test: types.let.annotation
-- expect: reject types
module Main exposing (..)


x =
    let
        f : a -> a
        f y =
            1
    in
    f
