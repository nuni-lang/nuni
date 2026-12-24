-- elmx-test: grammar.module.effects
-- expect: reject syntax
-- expect-region: 1:1-1:7
module Main exposing (..)


port out : String -> Cmd msg
