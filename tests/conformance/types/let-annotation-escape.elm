-- elmx-test: types.let.annotation
-- expect: reject types
-- ledger: let-annotation-escape-crash
module Main exposing (..)


f y =
    let
        g : a -> a
        g x =
            y
    in
    g
