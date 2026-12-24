-- expect: reject types
-- expect-region: 41:33-41:36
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
    case C of
        A n3 ->
            case (A (String.length "s5")) of
                A n5 ->
                    n3

                B s6 ->
                    ({ a = 72, b = "s54" }).a

                C ->
                    ({ a = n3, b = "s81" }).a

        B s4 ->
            case C of
                A n7 ->
                    (List.length [ 63, n7 ])

                B s8 ->
                    51

                C ->
                    49

        C ->
            (List.length ([] ++ "x"))


v11 : Int -> R -> Maybe String
v11 p9 p10 =
    case C of
        A n12 ->
            if (not True) then
                Nothing

            else
                Nothing

        B s13 ->
            (Just ("s31" ++ "s18"))

        C ->
            let
                l14 =
                    C
            in
            case Nothing of
                Just x15 ->
                    Nothing

                Nothing ->
                    (Just ({ p10 | a = 18 }).b)


v16 =
    case (v11 37 { a = 52, b = "s41" }) of
        Just x17 ->
            case (A (List.length [])) of
                A n18 ->
                    (List.length [ 65, n18 ])

                B s19 ->
                    68

                C ->
                    21

        Nothing ->
            case (Just ({ a = 6, b = "s81" }).b) of
                Just x20 ->
                    47

                Nothing ->
                    ((String.length "s21") + (v2 False))


v22 p21 =
    { p21 | a = (String.length "s44") }


v24 : R -> Int
v24 p23 =
    (v2 (not True))


v25 =
    case Nothing of
        Just x26 ->
            case (B x26) of
                A n27 ->
                    Nothing

                B s28 ->
                    (v11 (v2 True) { a = 31, b = "s96" })

                C ->
                    (Just (x26 ++ "s36"))

        Nothing ->
            (Just "s60")
