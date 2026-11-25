-- nuni-test: types.pattern.tuple
-- expect: accept
module Main exposing (..)


swap ( a, b ) =
    ( b, a )


third p =
    case p of
        ( _, _, c ) ->
            c
