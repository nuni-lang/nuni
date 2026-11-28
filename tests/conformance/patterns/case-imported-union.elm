-- nuni-test: patterns.case
-- expect: reject patterns
-- expect-region: 5:5-7:14
module Main exposing (..)


f r =
    case r of
        Ok x ->
            x
