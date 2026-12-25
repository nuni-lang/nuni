-- elmx-test: grammar.decl.instance
-- expect: reject syntax
-- expect-region: 5:5-5:7
module Main exposing (..)


instance Eq Bool where
    eq : Bool -> Bool -> Bool
    eq x y =
        x == y
