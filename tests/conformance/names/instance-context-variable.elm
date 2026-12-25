-- elmx-test: names.instance.head, names.context
-- expect: reject names
-- expect-region: 16:13-16:14
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


instance Eq b => Eq (Maybe a) where
    eq _ _ =
        True
