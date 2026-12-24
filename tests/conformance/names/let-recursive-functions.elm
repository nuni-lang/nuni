-- elmx-test: names.cycle
-- expect: accept
-- expect-type: x : number0
-- expect-resolved: x = ;
module Main exposing (..)


x =
    let
        f n =
            g n

        g n =
            f n
    in
    1
