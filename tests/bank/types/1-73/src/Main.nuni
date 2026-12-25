-- expect: reject types
-- expect-region: 35:28-35:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    80


v5 p4 =
    ({ a = 48, b = "s56" }).b


v6 =
    (A 40)


v9 p7 p8 =
    if ((56 == 15) && True) then
        { a = (List.length []), b = p8 }

    else
        case v6 of
            A n10 ->
                { a = (5 + "x"), b = p8 }

            B s11 ->
                { a = (v3 C True), b = ({ a = 31, b = "s71" }).b }

            C ->
                { a = 57, b = "s61" }


v14 p12 p13 =
    case p12 of
        A n15 ->
            [ n15, n15 ]

        B s16 ->
            [ 8, (v3 p12 p13) ]

        C ->
            [ ({ a = 18, b = "s19" }).a, (v3 v6 False) ]


v19 : Int -> Int -> U
v19 p17 p18 =
    case (Just "s17") of
        Just x20 ->
            case (Just "s35") of
                Just x21 ->
                    (A (70 + 19))

                Nothing ->
                    (A p17)

        Nothing ->
            v6


v22 =
    case (Just ({ a = 6, b = "s81" }).b) of
        Just x23 ->
            case (Just (v5 [])) of
                Just x24 ->
                    (v3 v6 False)

                Nothing ->
                    (String.length (String.fromInt 73))

        Nothing ->
            (String.length (String.fromInt 38))
