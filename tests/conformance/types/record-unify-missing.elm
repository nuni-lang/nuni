-- nuni-test: types.record.unify
-- expect: reject types
module Main exposing (..)


f : { a : Int } -> Int
f r =
    r.a


x =
    f { b = 1 }
