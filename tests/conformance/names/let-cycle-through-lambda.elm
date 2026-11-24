-- nuni-test: names.cycle
-- expect: reject names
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
