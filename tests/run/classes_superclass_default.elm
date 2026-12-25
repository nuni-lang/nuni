-- elmx-test: eval.class
module Main exposing (main)


class Describe a where
    describe : a -> String


class Describe a => Fancy a where
    fancy : a -> String
    fancy x =
        "*" ++ describe x ++ "*"

    plain : a -> String


type Shape
    = Circle
    | Square


instance Describe Shape where
    describe s =
        case s of
            Circle ->
                "circle"

            Square ->
                "square"


instance Fancy Shape where
    plain _ =
        "shape"


both : Fancy a => a -> String
both x =
    fancy x ++ " " ++ plain x ++ " " ++ describe x


main =
    both Circle ++ ", " ++ both Square
