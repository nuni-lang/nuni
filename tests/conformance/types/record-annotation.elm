-- elmx-test: types.record.annotation
-- expect: accept
-- expect-type: f : { x : elm/core:Basics.Int } -> elm/core:Basics.Int
-- expect-type: g : { t0 | x : elm/core:Basics.Int } -> elm/core:Basics.Int
-- expect-type: y : elm/core:Basics.Int
-- expect-resolved: f = ;
-- expect-resolved: g = ;
-- expect-resolved: y = app:Main.g ;
module Main exposing (..)


f : { x : Int } -> Int
f r =
    r.x


g : { r | x : Int } -> Int
g r =
    r.x


y =
    g { x = 1, y = "a" }
