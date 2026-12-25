-- elmx-test: types.class
-- expect: accept
module Main exposing (..)


f : Ord a => a -> a
f c =
    c


x =
    f { a = 1 }
