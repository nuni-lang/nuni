-- elmx-test: names.instance.head
-- expect: reject names
-- expect-region: 20:13-20:14
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


type alias A =
    T


instance Eq A where
    eq _ _ =
        True
