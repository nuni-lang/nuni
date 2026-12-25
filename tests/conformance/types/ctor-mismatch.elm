-- elmx-test: types.ctor
-- expect: reject types
-- expect-region: 10:5-10:8
module Main exposing (..)


type T a
    = T a


y : T String
y =
    T 1
