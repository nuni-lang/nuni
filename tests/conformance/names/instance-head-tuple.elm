-- elmx-test: names.instance.head
-- expect: reject names
-- expect-region: 16:13-16:21
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


instance Eq ( a, b ) where
    eq _ _ =
        True
