-- nuni-test: names.decl.alias
-- expect: accept
module Main exposing (..)


type alias Point =
    { x : Int, y : Int }


origin =
    Point 0 0
