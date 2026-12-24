-- expect: reject syntax
module Main exposing exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Bool -> U
v3 p1 p2 =
    let
        l4 =
            [ 91, 23 ]
    in
    if (not (not False)) then
        (A 87)

    else
        case (B ("s78" ++ "s18")) of
            A n5 ->
                (A (List.length []))

            B s6 ->
                C

            C ->
                (A (String.length "s1"))


v7 =
    if True then
        False

    else
        (not (55 < 90))


v9 p8 =
    case (Just ("s47" ++ "s93")) of
        Just x10 ->
            case (Just "s87") of
                Just x11 ->
                    x11

                Nothing ->
                    "s50"

        Nothing ->
            "s35"


v14 p12 p13 =
    let
        l15 =
            5
    in
    { a = 77, b = (String.fromInt 15) }


v17 : List Int -> String
v17 p16 =
    "s48"


v18 =
    45
