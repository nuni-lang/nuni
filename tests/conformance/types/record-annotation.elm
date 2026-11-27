-- nuni-test: types.record.annotation
-- expect: accept
module Main exposing (..)


f : { x : Int } -> Int
f r =
    r.x


g : { r | x : Int } -> Int
g r =
    r.x


y =
    g { x = 1, y = "a" }
