-- nuni-test: names.annotation
-- expect: accept
-- expect-type: f : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-resolved: f = ;
module Main exposing (..)


type alias F =
    Int -> Int


f : F
f x =
    x
