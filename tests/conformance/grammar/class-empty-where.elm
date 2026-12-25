-- elmx-test: grammar.decl.class
-- expect: reject syntax
-- expect-region: 7:1-7:2
module Main exposing (..)


class Ord a where


x =
    1
