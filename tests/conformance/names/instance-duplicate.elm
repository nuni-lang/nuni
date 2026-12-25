-- elmx-test: names.instance.duplicate
-- expect: reject names
-- expect-region: 21:10-21:14
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


instance Eq T where
    eq _ _ =
        True


instance Eq T where
    eq _ _ =
        False
