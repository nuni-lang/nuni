-- nuni-test: types.pattern.list
-- expect: reject types
module Main exposing (..)


x =
    case [ 1 ] of
        "a" :: _ ->
            1

        _ ->
            2
