-- nuni-test: grammar.module.effects
-- expect: reject syntax
effect module Main where { command = MyCmd } exposing (..)


type MyCmd msg
    = MyCmd
