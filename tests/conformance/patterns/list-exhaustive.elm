-- nuni-test: patterns.shape
-- expect: accept
-- expect-type: f : elm/core:List.List number0 -> number0
-- expect-resolved: f = elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)


f xs =
    case xs of
        [] ->
            0

        [ x ] ->
            x

        x :: y :: _ ->
            x + y
