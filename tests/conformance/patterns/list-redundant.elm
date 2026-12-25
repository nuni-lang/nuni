-- elmx-test: patterns.shape
-- expect: reject patterns
-- expect-region: 9:9-9:17
module Main exposing (..)


f xs =
    case xs of
        x :: _ ->
            x

        [ a, b ] ->
            a + b

        [] ->
            0
