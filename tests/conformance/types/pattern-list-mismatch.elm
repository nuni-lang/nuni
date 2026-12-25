-- elmx-test: types.pattern.list
-- expect: reject types
-- expect-region: 6:9-6:17
module Main exposing (..)


x =
    case [ 1 ] of
        "a" :: _ ->
            1

        _ ->
            2
