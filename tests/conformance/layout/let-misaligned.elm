-- elmx-test: layout.let
-- expect: reject syntax
module Main exposing (..)


x =
    let
        a =
            1

          b =
            2
    in
    a + b
