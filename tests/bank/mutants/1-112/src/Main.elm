-- expect: reject types
-- expect-region: 26:25-26:26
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
    case (Just "s32") of
        Just x4 ->
            if ((54 + 92) < 22) then
                []

            else
                []

        Nothing ->
            case (Just (0 ++ "s73")) of
                Just x5 ->
                    (List.map (\e6 -> (List.length [])) (List.map (\e7 -> 76) []))

                Nothing ->
                    (List.map (\e8 -> (p2 + e8)) (List.map (\e9 -> e9) []))


v12 : Int -> Int -> Bool
v12 p10 p11 =
    (not False)


v15 p13 p14 =
    case C of
        A n16 ->
            Nothing

        B s17 ->
            case (B "s92") of
                A n18 ->
                    (Just ({ a = 73, b = s17 }).b)

                B s19 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v21 p20 =
    (String.fromInt 87)


v23 p22 =
    case C of
        A n24 ->
            case (A 84) of
                A n26 ->
                    (v15 (v3 { a = n26, b = "s71" } 38) (v21 "s69"))

                B s27 ->
                    Nothing

                C ->
                    (Just ("s19" ++ "s24"))

        B s25 ->
            Nothing

        C ->
            if (not (v12 29 33)) then
                (Just (v21 "s38"))

            else
                (Just "s83")


v28 : U
v28 =
    (A 38)


v29 : Bool
v29 =
    ((String.length "s7") == (41 + 4))
