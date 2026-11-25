-- nuni-test: types.ctor
-- expect: reject types
module Main exposing (..)


type T a
    = T a


y : T String
y =
    T 1
