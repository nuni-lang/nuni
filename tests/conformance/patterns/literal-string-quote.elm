-- elmx-test: patterns.literal
-- expect: reject patterns
-- expect-region: 9:9-9:16
module Main exposing (..)


f s =
    case s of
        "it's" ->
            1

        "it\'s" ->
            2

        _ ->
            3
