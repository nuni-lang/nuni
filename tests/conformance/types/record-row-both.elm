-- elmx-test: types.record.access
-- expect: accept
-- expect-type: h : { t0 | x : t1, y : t2 } -> (t1, t2)
-- expect-type: k : (number0, elm/core:String.String)
-- expect-resolved: h = ;
-- expect-resolved: k = app:Main.h ;
module Main exposing (..)


h r =
    ( r.x, r.y )


k =
    h { x = 1, y = "a", z = 'c' }
