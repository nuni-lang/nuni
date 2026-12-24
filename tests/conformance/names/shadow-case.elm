-- elmx-test: names.shadowing
-- expect: reject names
-- expect-region: 6:9-6:10
module Main exposing (..)


f y =
    case y of
        y ->
            y
