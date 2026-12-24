-- elmx-test: names.decl.alias
-- expect: reject names
module Main exposing (..)


type alias A =
    List a
