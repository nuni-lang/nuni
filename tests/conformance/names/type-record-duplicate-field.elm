-- nuni-test: names.type
-- expect: reject names
module Main exposing (..)


x : { a : Int, a : Int } -> ()
x r =
    ()
