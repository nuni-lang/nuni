-- nuni-test: patterns.literal
-- expect: reject patterns
-- expect-region: 9:9-9:13
module Main exposing (..)


f n =
    case n of
        16 ->
            1

        0x10 ->
            2

        _ ->
            3
