-- elmx-test: types.case
-- expect: reject types
-- expect-region: 8:13-8:14
module Main exposing (..)


f : Int -> String
f n =
    case n of
        x ->
            x
