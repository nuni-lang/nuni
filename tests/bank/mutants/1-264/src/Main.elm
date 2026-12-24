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
    { a = (String.length "s9"), b = (String.fromInt 64) }


v3 : List Int
= v3
    if True then
        if (not (34 == 8)) then
            (List.map (\e4 -> (String.length "s7")) (List.map (\e5 -> 4) []))

        else
            case (Just "s18") of
                Just x6 ->
                    [ ({ a = 53, b = x6 }).a, 36 ]

                Nothing ->
                    []

    else
        case (Just (String.fromInt 35)) of
            Just x7 ->
                []

            Nothing ->
                []


v9 : Bool -> U
v9 p8 =
    (A (List.length []))
