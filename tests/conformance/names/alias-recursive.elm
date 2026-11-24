-- nuni-test: names.decl.alias
-- expect: reject names
module Main exposing (..)


type alias A =
    { next : B }


type alias B =
    List A
