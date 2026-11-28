-- nuni-test: types.ctor
-- expect: reject types
-- regress: M4-CP2-R1-B1
module Main exposing (..)


type Box number
    = Box number


x =
    Box "a"
