-- elmx-test: names.annotation
-- expect: reject names
module Main exposing (..)


x =
    let
        f : Int
        f y =
            y
    in
    1
