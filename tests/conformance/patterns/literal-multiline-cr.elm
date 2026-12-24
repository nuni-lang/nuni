-- elmx-test: patterns.literal
-- expect: reject patterns
-- expect-region: 9:9-9:15
module Main exposing (..)


f s =
    case s of
        """ab""" ->
            1

        "a\rb" ->
            2

        _ ->
            3
