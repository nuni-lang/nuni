-- elmx-test: layout.let, grammar.decl.annotation
-- expect: reject syntax
module Main exposing (..)


x =
    let
        f : Int
        g =
            1
    in
    1
