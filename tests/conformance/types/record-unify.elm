-- nuni-test: types.record.unify
-- expect: accept
-- expect-type: r : { a : number0, b : elm/core:String.String }
-- expect-type: same : t0 -> t0 -> t0
-- expect-resolved: r = app:Main.same ;
-- expect-resolved: same = ;
module Main exposing (..)


same : a -> a -> a
same x _ =
    x


r =
    same { a = 1, b = "s" } { b = "t", a = 2 }
