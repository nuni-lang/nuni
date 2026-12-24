-- elmx-test: types.pattern.list
-- expect: accept
-- expect-type: f : elm/core:List.List number0 -> number0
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
