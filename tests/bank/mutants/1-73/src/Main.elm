-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    case (B "s80") of
        A n3 ->
            (Just ({ a = 33, b = "s83" }).b)

        B s4 ->
            (Just (s4 ++ "s66"))

        C ->
            (Just "s96")


v5 =
    if ((56 == 15) && True) then
        (Just ({ a = 35, b = "s57" }).b)

    else
        case Nothing of
            Just x6 ->
                (v2 (5 < 14))

            Nothing ->
                Nothing


v9 p7 p8 =
    { a = (String.length "s75"), b = ({ a = p7, b = "s81" }).b }


v10 =
    case (B "s70") of
        A n11 ->
            []

        B s12 -
            []

        C ->
            let
                l13 =
                    (List.length [ 4, 70 ])
            in
            (List.map (\e14 -> l13) (List.map (\e15 -> l13) []))
