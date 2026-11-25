-- nuni-test: types.ctor
-- expect: reject types
module Main exposing (..)


type alias A =
    Int


type T
    = T A


y =
    T "a"
