-- expect: reject types
-- expect-region: 36:21-36:24
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    let
        l2 =
            (({ a = 96, b = "s70" }).a + (String.length "s14"))
    in
    (List.map (\e3 -> (l2 + e3)) (List.map (\e4 -> e4) []))


v7 : Int -> Int -> Bool
v7 p5 p6 =
    (not False)


v10 p8 p9 =
    case C of
        A n11 ->
            Nothing

        B s12 ->
            case (A "x") of
                A n13 ->
                    (Just p9)

                B s14 ->
                    (Just (String.fromInt 60))

                C ->
                    (Just s12)

        C ->
            (Just ({ a = 83, b = "s9" }).b)


v17 p15 p16 =
    if (False && (31 < 29)) then
        case p15 of
            A n18 ->
                (v10 v1 "s60")

            B s19 ->
                (v10 [ 71, 38 ] s19)

            C ->
                (v10 (p16 :: v1) "s28")

    else
        case (B "s25") of
            A n20 ->
                (v10 [ p16, 64 ] "s83")

            B s21 ->
                (v10 (p16 :: []) s21)

            C ->
                (Just (String.fromInt 7))


v24 : Maybe String -> List Int -> List Int
v24 p22 p23 =
    case C of
        A n25 ->
            case p22 of
                Just x27 ->
                    [ n25, 67 ]

                Nothing ->
                    [ n25, n25 ]

        B s26 ->
            (List.map (\e28 -> (List.length [])) [])

        C ->
            []


v30 p29 =
    C
