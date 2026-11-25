-- nuni-test: types.ctor
-- expect: accept
module Main exposing (..)


type Box number
    = Box number


x =
    Box 1


y =
    Box 2.5
