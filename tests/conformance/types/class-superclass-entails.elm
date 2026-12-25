-- elmx-test: types.context.annotation, types.instance.superclass
-- expect: accept
module Main exposing (..)


class Describe a where
    describe : a -> String

    twice : a -> String
    twice x =
        describe x ++ describe x


type Color
    = Red
    | Green


instance Describe Color where
    describe c =
        case c of
            Red ->
                "red"

            Green ->
                "green"


class Describe a => Fancy a where
    fancy : a -> String


instance Fancy Color where
    fancy c =
        "*" ++ describe c ++ "*"


both : Fancy a => a -> String
both x =
    fancy x ++ twice x


main =
    both Red
