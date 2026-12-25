-- elmx-test: types.pattern.list
-- expect: accept
-- expect-type: f : elm/core:List.List t0 -> t0
-- expect-resolved: f = ;
module Main exposing (..)


f xs =
    case xs of
        [] ->
            0

        [ x ] ->
            x

        x :: y :: rest ->
            y
