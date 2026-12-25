-- elmx-test: patterns.literal
-- expect: reject patterns
-- expect-region: 9:9-9:13
module Main exposing (..)


f c =
    case c of
        '"' ->
            1

        '\"' ->
            2

        _ ->
            3
