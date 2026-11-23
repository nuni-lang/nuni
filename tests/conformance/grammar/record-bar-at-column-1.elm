-- nuni-test: grammar.decl.type
-- expect: reject syntax
module Main exposing (..)


type alias R r =
    { r
| f : Int }
