-- nuni-test: types.call
-- expect: reject types
module Main exposing (..)


len : String -> Int
len _ =
    0


x =
    len 1
