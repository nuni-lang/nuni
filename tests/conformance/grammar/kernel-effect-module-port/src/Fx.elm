-- nuni-test: grammar.module.effects
-- expect: reject syntax
effect module Fx where { command = MyCmd } exposing (..)


type MyCmd msg
    = MyCmd


port out : Int
