-- elmx-test: types.pattern.literal
-- expect: reject types
-- expect-region: 6:9-6:10
module Main exposing (..)


x =
    case 1.5 of
        1 ->
            0

        _ ->
            1
