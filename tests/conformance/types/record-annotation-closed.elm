-- elmx-test: types.record.annotation
-- expect: reject types
-- expect-region: 10:7-10:23
module Main exposing (..)


f : { x : Int } -> Int
f r =
    r.x


y =
    f { x = 1, y = 2 }
