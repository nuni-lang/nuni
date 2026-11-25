-- nuni-test: types.pattern.literal
-- expect: reject types
module Main exposing (..)


x =
    case 1.5 of
        1 ->
            0

        _ ->
            1
