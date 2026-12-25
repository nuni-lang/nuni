-- elmx-test: types.call
-- expect: reject types
-- expect-region: 10:9-10:10
module Main exposing (..)


len : String -> Int
len _ =
    0


x =
    len 1
