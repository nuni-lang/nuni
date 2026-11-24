-- nuni-test: names.pattern
-- expect: reject names
module Main exposing (..)


f m =
    case m of
        Nothing x ->
            x

        _ ->
            0
