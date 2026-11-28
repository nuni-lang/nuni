-- nuni-test: names.decl.alias
-- expect: reject names
-- expect-region: 4:12-4:13
module Main exposing (..)


type alias A =
    { next : B }


type alias B =
    List A
