-- nuni-test: grammar.module.effects
-- expect: reject syntax
module Main exposing (..)


port out : String -> Cmd msg
