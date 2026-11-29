-- nuni-test: main.type
-- expect: reject patterns
-- expect-region: 9:5-11:14
module Main exposing (..)


main =
    f Nothing


f m =
    case m of
        Just x ->
            x
