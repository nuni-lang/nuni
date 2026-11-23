-- nuni-test: grammar.module.effects
-- expect: reject syntax
port module Ports exposing (..)


port out : String -> Cmd msg
