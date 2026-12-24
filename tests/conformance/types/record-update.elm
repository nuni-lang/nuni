-- elmx-test: types.record.update
-- expect: accept
-- expect-type: f : { t0 | x : number1 } -> { t0 | x : number1 }
-- expect-type: y : { x : number0, z : elm/core:String.String }
-- expect-resolved: f = ;
-- expect-resolved: y = app:Main.f ;
module Main exposing (..)


f r =
    { r | x = 1 }


y =
    f { x = 2, z = "a" }
