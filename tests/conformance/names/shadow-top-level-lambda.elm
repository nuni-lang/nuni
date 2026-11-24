-- nuni-test: names.shadowing
-- expect: reject names
module Main exposing (..)


x =
    1


f =
    \x -> x
