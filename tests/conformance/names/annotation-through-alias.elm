-- nuni-test: names.annotation
-- expect: accept
module Main exposing (..)


type alias F =
    Int -> Int


f : F
f x =
    x
