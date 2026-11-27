-- nuni-test: types.record.annotation
-- expect: reject types
module Main exposing (..)


f : { x : Int } -> Int
f r =
    r.x


y =
    f { x = 1, y = 2 }
