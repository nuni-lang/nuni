-- elmx-test: types.instance.superclass
-- expect: reject types
-- expect-region: 36:10-36:24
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


instance Describe a => Describe (List a) where
    describe xs =
        String.concat (List.map describe xs)


instance Fancy (List a) where
    fancy _ =
        "[]"


main =
    fancy [ Red ]
