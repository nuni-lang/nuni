-- nuni-test: patterns.literal
-- expect: reject patterns
-- expect-region: 10:9-10:27
module Main exposing (..)


f s =
    case s of
        """a
            b""" ->
            1

        "a\n            b" ->
            2

        _ ->
            3
