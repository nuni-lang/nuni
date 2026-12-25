-- elmx-test: names.pattern
-- expect: accept
-- expect-type: f : elm/core:Maybe.Maybe (t0, elm/core:List.List t0) -> elm/core:List.List t0
-- expect-resolved: f = elm/core:List.cons ; elm/core:List.cons(_,elm/core:List.cons(_,_))
module Main exposing (..)


f m =
    case m of
        Just ( a, [ b ] ) ->
            a :: b :: []

        _ ->
            []
