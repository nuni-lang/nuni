-- elmx-test: names.class
-- expect: accept
module Main exposing (..)


class C a where
    c : a -> Int


class C a => D a where
    d : a -> Int


class (C a, D a) => E a where
    e : a -> Int
