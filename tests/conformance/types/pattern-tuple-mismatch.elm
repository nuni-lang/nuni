-- elmx-test: types.pattern.tuple
-- expect: reject types
-- expect-region: 6:9-6:20
module Main exposing (..)


x =
    case ( 1, 2 ) of
        ( a, b, c ) ->
            a
