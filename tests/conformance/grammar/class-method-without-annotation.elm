-- elmx-test: grammar.decl.class
-- expect: reject syntax
-- expect-region: 5:5-5:7
module Main exposing (..)


class Ord a where
    lt x y =
        True
