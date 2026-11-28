-- nuni-test: names.cycle
-- expect: reject names
-- expect-region: 8:9-8:10
module Main exposing (..)

-- Even through a lambda, a `let` value may not be in a cycle.


x =
    let
        a =
            \_ -> b

        b =
            a
    in
    a
