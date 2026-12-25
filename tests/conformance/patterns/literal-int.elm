-- elmx-test: patterns.literal
-- expect: reject patterns
-- expect-region: 5:5-10:18
module Main exposing (..)


f n =
    case n of
        0 ->
            "zero"

        1 ->
            "one"
