-- elmx-test: types.instance.superclass
-- expect: reject types
-- expect-region: 35:10-35:21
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


type Shape
    = Circle


instance Fancy Shape where
    fancy _ =
        "o"


main =
    fancy Circle
