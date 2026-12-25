-- elmx-test: types.kind.instance
-- expect: reject types
-- expect-region: 12:10-12:24
module Main exposing (..)


class Container f where
    wrap : a -> f a


type Pair a b
    = Pair a b


instance Container Pair where
    wrap x =
        Pair x x
