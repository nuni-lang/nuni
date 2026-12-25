-- elmx-test: eval.class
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


instance Describe a => Describe (List a) where
    describe xs =
        String.concat (List.map describe xs)


label : Describe a => a -> String
label x =
    "<" ++ twice x ++ ">"


main =
    label [ Red, Green ]
