-- elmx-test: names.cycle
-- expect: reject names
-- expect-region: 6:9-6:10
module Main exposing (..)


x =
    let
        a =
            b

        b =
            a
    in
    a
