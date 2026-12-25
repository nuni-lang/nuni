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


instance Describe a => Describe (List a) where
    describe xs =
        "[" ++ String.join "," (List.map describe xs) ++ "]"


report : Describe a => a -> String
report x =
    let
        tagged y =
            "<" ++ describe y ++ ">"

        twice y =
            tagged y ++ tagged [ y ]

        unused y =
            describe [ [ y ] ]
    in
    twice x ++ " " ++ tagged seven ++ " " ++ twice [ Red, Green ]


seven : Int
seven =
    7


main =
    report Green ++ " | " ++ report (seven - 6)
