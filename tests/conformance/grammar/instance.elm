-- elmx-test: grammar.decl.instance, names.instance.head
-- expect: accept
module Main exposing (..)


class Eq a where
    eq : a -> a -> Bool


instance (Eq e, Eq a) => Eq (Result e a) where
    eq x y =
        case ( x, y ) of
            ( Ok a, Ok b ) ->
                eq a b

            ( Err a, Err b ) ->
                eq a b

            _ ->
                False
