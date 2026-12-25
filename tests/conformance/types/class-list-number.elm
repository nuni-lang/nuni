-- elmx-test: types.class
-- expect: reject types
-- expect-region: 10:7-10:12
module Main exposing (..)


n : Num a => a -> a
n x =
    x


k =
    n [ 1 ]
