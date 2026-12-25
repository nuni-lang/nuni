-- elmx-test: eval.class
module Main exposing (main)


class Describe a where
    describe : a -> String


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


instance Describe Int where
    describe n =
        String.fromInt n


names : Describe a => List a -> List String
names =
    List.map describe


main =
    String.join " " (names [ Red, Green ] ++ names [ 1, 2 ])
