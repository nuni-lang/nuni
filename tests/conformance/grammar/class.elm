-- elmx-test: grammar.decl.class, layout.block, names.class
-- expect: accept
module Main exposing (..)


class Equal a where
    equal : a -> a -> Bool


class Equal a => Ordered a where
    compare : a -> a -> Order

    lt : a -> a -> Bool
    lt x y =
        compare x y == LT
