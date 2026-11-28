-- nuni-test: patterns.shape
-- expect: reject patterns
-- expect-region: 5:5-10:14
module Main exposing (..)


f xs =
    case xs of
        [] ->
            0

        [ x ] ->
            x
