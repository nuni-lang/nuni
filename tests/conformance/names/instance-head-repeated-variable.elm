-- elmx-test: names.instance.head
-- expect: reject names
-- expect-region: 20:14-20:19
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


type T
    = T


type P a b
    = P a b


instance Eq (P a a) where
    eq _ _ =
        True
