-- nuni-test: names.pattern
-- expect: reject names
-- expect-region: 6:9-6:18
module Main exposing (..)


f m =
    case m of
        Nothing x ->
            x

        _ ->
            0
