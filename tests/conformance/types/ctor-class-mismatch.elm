-- nuni-test: types.ctor
-- expect: reject types
module Main exposing (..)


type Box number
    = Box number


x =
    Box "a"
