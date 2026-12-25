-- elmx-test: grammar.decl.doc
-- expect: reject syntax
-- expect-region: 9:1-9:1
module Main exposing (..)


x =
    1


{-| Nothing follows. -}
