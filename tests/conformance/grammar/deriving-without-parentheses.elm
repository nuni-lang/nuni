-- elmx-test: grammar.decl.deriving
-- expect: reject syntax
-- expect-region: 4:35-4:37
module Main exposing (..)


type Color = Red | Green deriving Eq
