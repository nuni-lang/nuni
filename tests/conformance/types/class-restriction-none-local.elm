-- elmx-test: types.restriction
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


instance Describe a => Describe (List a) where
    describe xs =
        String.concat (List.map describe xs)


main =
    let
        d =
            describe
    in
    d Red ++ d [ Red ]
