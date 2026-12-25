-- nuni-test: types.record.unify
-- expect: reject types
-- expect-region: 10:7-10:16
module Main exposing (..)


f : { a : Int } -> Int
f r =
    r.a


x =
    f { b = 1 }
