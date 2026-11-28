-- nuni-test: patterns.destructure
-- expect: reject patterns
-- expect-region: 6:10-6:16
module Main exposing (..)


f m =
    let
        (Just x) =
            m
    in
    x
