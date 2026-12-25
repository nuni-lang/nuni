-- elmx-test: types.context, types.instance
-- expect: reject types
-- expect-region: 32:5-32:11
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


twice2 x =
    twice x


main =
    twice2 "s"
