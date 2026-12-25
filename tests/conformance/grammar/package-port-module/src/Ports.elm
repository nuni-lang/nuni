-- elmx-test: grammar.module.effects
-- expect: reject syntax
-- expect-region: 1:1-1:12
port module Ports exposing (..)


port out : String -> Cmd msg
