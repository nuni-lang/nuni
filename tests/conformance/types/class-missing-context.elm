-- elmx-test: types.context.annotation
-- expect: reject types
-- expect-region: 29:5-29:13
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


label : a -> String
label x =
    describe x


main =
    label Red
