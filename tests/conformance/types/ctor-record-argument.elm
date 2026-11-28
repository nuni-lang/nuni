-- nuni-test: types.ctor
-- expect: reject types
-- regress: M4-CP2-R1-B2
module Main exposing (..)


type T
    = T { x : Int }


z =
    T 1
