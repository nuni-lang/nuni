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
    if (82 < (33 + 48)) then
        { a = (41 + 36), b = "s94" }

    else
        case (B p1) of
            A n3 ->
                { a = n3, b = ("s74" ++ "s86") }

            B s4 ->
                { a = 35, b = ({ a = 82, b = "s4" }).b }

            C ->
                { a = 13, b = (String.fromInt 75) }


v7 : U -> Int -> Maybe String
v7 p5 p6 =
    if ((not True) && (False && True)) then
        (Just "s70")

    else
        case C of
            A n8 ->
                Nothing

            B s9 ->
                (Just s9)

            C ->
                (Just "s26")


v11 p10 =
    if (not (55 < 11)) then
        let
            l12 =
                (List.map (\e13 -> 14) [])
        in
        C

    else
        case (Just "s26") of
            Just x14 ->
                (A (11 + 95))

            Nothing ->
                (B ("s66" ++ "s47"))


v17 p15 p16 =
    case (A (List.length [])) of
        A n18 ->
            case (A n18) of
                A n20 ->
                    (List.map (\e22 -> 48) [])

                B s21 ->
                    []

                C ->
                    []

        B s19 ->
            (37 :: (List.map (\e23 -> e23) []))

        C ->
            case p16 of
                A n24 ->
                    (List.map (\e26 -> 40) [ [ 93, n24 ])

                B s25 ->
                    []

                C ->
                    (({ p15 | a = 50 }).a :: [ 35, 98 ])


v28 p27 =
    let
        l29 =
            5
    in
    (v7 (A 58) l29)


v30 : List Int
v30 =
    [ 66, 45 ]
