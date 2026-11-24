-- nuni-test: names.shadowing
-- expect: reject names
module Main exposing (..)


f y =
    case y of
        y ->
            y
