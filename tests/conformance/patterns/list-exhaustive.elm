-- elmx-test: patterns.shape
-- expect: accept
-- expect-type: f : elm/core:List.List t0 -> t0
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
