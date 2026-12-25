-- elmx-test: types.var-app
-- expect: reject types
-- expect-region: 14:11-14:14
module Main exposing (..)


class Container f where
    wrap : a -> f a


twice : Container f => f Int -> List (f Int)
twice x =
    [ x, x ]


bad =
    twice "s"
