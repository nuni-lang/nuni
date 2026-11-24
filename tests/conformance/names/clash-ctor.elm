-- nuni-test: names.decl.clash
-- expect: reject names
module Main exposing (..)


type A
    = X


type alias X =
    { x : Int }
