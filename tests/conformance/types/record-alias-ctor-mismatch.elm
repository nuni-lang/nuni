-- nuni-test: types.record.alias
-- expect: reject types
module Main exposing (..)


type alias P =
    { x : Int, y : Int }


p =
    P 1 "a"
