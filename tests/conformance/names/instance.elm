-- elmx-test: names.instance.head, names.instance.methods, names.context
-- expect: accept
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool

    ne : a -> a -> Bool
    ne x y =
        not (eq x y)


class Box f


type Pair a b
    = Pair a b


instance (Eq a, Eq b) => Eq (Pair a b) where
    eq (Pair a b) (Pair c d) =
        eq a c && eq b d


instance Eq a => Eq (List a) where
    eq _ _ =
        True


instance Box (Pair a)
