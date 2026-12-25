-- elmx-test: names.instance.head
-- expect: reject names
-- expect-region: 16:14-16:23
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


instance Eq (Maybe Int) where
    eq _ _ =
        True
