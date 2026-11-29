-- expect: reject types
-- expect-region: 18:18-18:21
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    ({ a = (47 + "x"), b = "s14" }).b


v3 p2 =
    if True then
        { a = (List.length p2), b = "s48" }

    else
        case (A ({ a = 13, b = "s11" }).a) of
            A n4 ->
                { a = 93, b = "s14" }

            B s5 ->
                { a = 67, b = ({ a = 53, b = s5 }).b }

            C ->
                { a = (11 + 95), b = ({ a = 30, b = "s47" }).b }


v8 p6 p7 =
    case (A 78) of
        A n9 ->
            case (Just ({ a = n9, b = "s8" }).b) of
                Just x11 ->
                    []

                Nothing ->
                    [ n9, 76 ]

        B s10 ->
            let
                l12 =
                    (A (String.length v1))
            in
            (List.map (\e13 -> 40) [ 47, 93 ])

        C ->
            case (Just "s87") of
                Just x14 ->
                    [ (List.length []), (List.length []) ]

                Nothing ->
                    [ (List.length []), (String.length "s19") ]


v15 =
    let
        l16 =
            (v8 { a = 18, b = "s58" } (B "s75"))
    in
    (v3 l16)


v17 =
    case (B (String.fromInt 82)) of
        A n18 ->
            { a = n18, b = (String.fromInt 16) }

        B s19 ->
            { a = 44, b = ("s3" ++ "s91") }

        C ->
            { a = 96, b = v1 }


v20 =
    case (A (6 + 44)) of
        A n21 ->
            []

        B s22 ->
            if ((False && True) && True) then
                (84 :: [])

            else
                (v8 v15 (A 73))

        C ->
            case Nothing of
                Just x23 ->
                    []

                Nothing ->
                    (List.map (\e24 -> (List.length [])) (50 :: []))
