-- nuni-test: types.pattern.tuple
-- expect: reject types
module Main exposing (..)


x =
    case ( 1, 2 ) of
        ( a, b, c ) ->
            a
