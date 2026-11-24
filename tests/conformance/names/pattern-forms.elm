-- nuni-test: names.pattern
-- expect: accept
module Main exposing (..)


f m =
    case m of
        Just ( a, [ b ] ) ->
            a :: b :: []

        _ ->
            []
