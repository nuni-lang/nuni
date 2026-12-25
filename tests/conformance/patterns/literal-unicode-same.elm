-- elmx-test: patterns.literal
-- expect: reject patterns
-- expect-region: 9:9-9:20
module Main exposing (..)


f s =
    case s of
        "\u{0041}" ->
            1

        "\u{00041}" ->
            2

        _ ->
            3
