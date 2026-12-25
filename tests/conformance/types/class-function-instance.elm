-- elmx-test: types.instance
-- expect: reject types
-- expect-region: 28:5-28:13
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


main =
    describe (\x -> x ++ "")
