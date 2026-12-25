-- expect: reject types
-- expect-region: 28:68-28:71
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
    if (not (37 == 78)) then
        case Nothing of
            Just x4 ->
                []

            Nothing ->
                []

    else
        case (Just "s17") of
            Just x5 ->
                (({ a = 96, b = x5 }).a :: (List.map (\e6 -> (e6 + "x")) []))

            Nothing ->
                (List.map (\e7 -> (32 + e7)) [ 97, 79 ])


v10 : Int -> Bool -> Int
v10 p8 p9 =
    p8


v13 p11 p12 =
    case C of
        A n14 ->
            Nothing

        B s15 ->
            case (B "s92") of
                A n16 ->
                    (Just ({ a = 73, b = s15 }).b)

                B s17 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v19 p18 =
    (String.fromInt 87)


v21 p20 =
    case C of
        A n22 ->
            case (A 84) of
                A n24 ->
                    (v13 (v3 C C) ("s79" ++ "s71"))

                B s25 ->
                    (v13 [] "s79")

                C ->
                    (Just ("s19" ++ "s24"))

        B s23 ->
            Nothing

        C ->
            if ((66 < 25) && (33 < 22)) then
                (v13 (27 :: []) "s10")

            else
                Nothing
