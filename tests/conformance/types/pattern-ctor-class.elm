-- elmx-test: types.pattern.ctor
-- expect: reject types
-- expect-region: 14:9-14:16
module Main exposing (..)


type Box number
    = Box number


f (Box n) =
    n


x =
    case Box 1 of
        Box "a" ->
            1

        _ ->
            2
