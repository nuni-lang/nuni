-- elmx-test: names.class
-- expect: reject names
-- expect-region: 4:14-4:15
module Main exposing (..)


class D a => C a where
    c : a -> Int


class E a => D a where
    d : a -> Int


class C a => E a where
    e : a -> Int
