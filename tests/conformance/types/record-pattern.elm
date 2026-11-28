-- nuni-test: types.record.pattern
-- expect: accept
-- expect-type: f : { t0 | x : t1, y : t2 } -> (t1, t2)
-- expect-type: z : (number0, elm/core:String.String)
-- expect-resolved: f = ;
-- expect-resolved: z = app:Main.f ;
module Main exposing (..)


f { x, y } =
    ( x, y )


z =
    f { x = 1, y = "a", w = () }
