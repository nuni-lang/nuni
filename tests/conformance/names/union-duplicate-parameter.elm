-- nuni-test: names.decl.union
-- expect: reject names
module Main exposing (..)


type T a a
    = T a
