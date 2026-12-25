-- expect: reject names
-- expect-region: 42:1-42:4
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    case Nothing of
        Just x2 ->
            26

        Nothing ->
            case (B ({ a = 5, b = "s91" }).b) of
                A n3 ->
                    n3

                B s4 ->
                    (String.length s4)

                C ->
                    (List.length (77 :: []))


v7 p5 p6 =
    C


v10 p8 p9 =
    ({ a = 64, b = "s95" }).b


v10 p8 p9 =
    ({ a = 64, b = "s95" }).b
