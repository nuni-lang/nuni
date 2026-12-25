-- elmx-test: types.restriction, types.ambiguity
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


shown =
    twice


main =
    shown Red
