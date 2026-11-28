-- nuni-test: patterns.argument
-- expect: reject patterns
-- expect-region: 4:4-4:10
module Main exposing (..)


f (Just x) =
    x
