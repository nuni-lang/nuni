-- nuni-test: names.pattern
-- expect: reject names
module Main exposing (..)


type alias P =
    { x : Int, y : Int }


f (P x y) =
    x
