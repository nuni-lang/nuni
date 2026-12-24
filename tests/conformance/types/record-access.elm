-- elmx-test: types.record.access
-- expect: accept
-- expect-type: f : { t0 | x : t1 } -> t1
-- expect-type: y : number0
-- expect-resolved: f = ;
-- expect-resolved: y = app:Main.f ;
module Main exposing (..)


f r =
    r.x


y =
    f { x = 1, z = "a" }
