-- elmx-test: types.instance
-- expect: reject types
-- expect-region: 13:5-13:13
module Main exposing (..)


class Describe a where
    describe : a -> String


class Container f where
    change : (a -> b) -> f a -> f b


g x =
    describe (change (\y -> y + 1) x)
