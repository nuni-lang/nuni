-- nuni-test: patterns.shape
-- expect: accept
-- expect-type: f : { t0 | x : t1 } -> (t1, { t0 | x : t1 })
-- expect-resolved: f = ;
module Main exposing (..)


f r =
    case r of
        ({ x } as whole) ->
            ( x, whole )
