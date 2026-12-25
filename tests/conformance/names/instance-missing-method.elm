-- elmx-test: names.instance.methods
-- expect: reject names
-- expect-region: 16:10-16:14
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


instance Eq T where
    ne _ _ =
        False
