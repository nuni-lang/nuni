-- nuni-test: types.record.access
-- expect: accept
-- expect-type: f : { t0 | x : t1 } -> t1
-- expect-type: g : number0
-- expect-resolved: f = ;
-- expect-resolved: g = ;
module Main exposing (..)


f =
    .x


g =
    .x { x = 1 }
