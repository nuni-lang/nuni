-- nuni-test: grammar.module.effects
-- expect: reject syntax
module Ports exposing (..)


port out : String -> Cmd msg
