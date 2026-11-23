-- nuni-test: grammar.module.effects
-- expect: reject names
effect module Fx where { command = MyCmd } exposing (..)


type MyCmd msg
    = MyCmd
