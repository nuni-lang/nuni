-- elmx-test: names.context, names.class
-- expect: reject names
-- expect-region: 7:10-7:11
module Main exposing (..)


class Eq a


class Eq b => Ord a where
    compare : a -> a -> Order
