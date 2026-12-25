-- elmx-test: types.kind.instance
-- expect: reject types
-- expect-region: 8:10-8:32
module Main exposing (..)


class Container f where
    wrap : a -> f a


instance Container (Result e a) where
    wrap x =
        Ok x
