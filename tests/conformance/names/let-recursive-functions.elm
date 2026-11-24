-- nuni-test: names.cycle
-- expect: accept
module Main exposing (..)


x =
    let
        f n =
            g n

        g n =
            f n
    in
    1
