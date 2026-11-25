-- nuni-test: types.pattern.list
-- expect: accept
module Main exposing (..)


f xs =
    case xs of
        [] ->
            0

        [ x ] ->
            x

        x :: y :: rest ->
            y
