-- elmx-test: names.instance.methods
-- expect: reject names
-- expect-region: 20:5-20:10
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

    equal _ _ =
        True
