-- nuni-test: types.ctor
-- expect: reject types
module Main exposing (..)


type T
    = T { x : Int }


z =
    T 1
