-- elmx-test: types.pattern.alias
-- expect: accept
-- expect-type: f : (t0, t1) -> ((t0, t1), t0)
-- expect-resolved: f = ;
module Main exposing (..)


f (( a, b ) as p) =
    ( p, a )
