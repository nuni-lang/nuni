-- nuni-test: types.record.annotation
-- expect: reject types
module Main exposing (..)


f : { r | x : Int } -> { r | x : Int }
f r =
    { x = 1 }
