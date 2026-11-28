-- nuni-test: types.pattern.tuple
-- expect: accept
-- expect-type: swap : (t0, t1) -> (t1, t0)
-- expect-type: third : (t0, t1, t2) -> t2
-- expect-resolved: swap = ;
-- expect-resolved: third = ;
module Main exposing (..)


swap ( a, b ) =
    ( b, a )


third p =
    case p of
        ( _, _, c ) ->
            c
