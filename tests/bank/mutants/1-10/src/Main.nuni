-- expect: reject names
-- expect-region: 114:1-114:4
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
    case (A (85 + 76)) of
        A n3 ->
            (B (String.fromInt 36))

        B s4 ->
            case (Just "s53") of
                Just x5 ->
                    C

                Nothing ->
                    (A ({ a = 55, b = "s21" }).a)

        C ->
            if True then
                (A 37)

            else
                (A ({ a = 23, b = "s92" }).a)


v8 : Bool -> List Int -> R
v8 p6 p7 =
    let
        l9 =
            []
    in
    case (B ("s58" ++ "s75")) of
        A n10 ->
            let
                l12 =
                    (String.length "s79")
            in
            case (Just (String.fromInt 44)) of
                Just x13 ->
                    { a = n10, b = "s68" }

                Nothing ->
                    { a = l12, b = "s19" }

        B s11 ->
            let
                l14 =
                    { a = 59, b = s11 }
            in
            case (Just s11) of
                Just x15 ->
                    { l14 | a = 58 }

                Nothing ->
                    l14

        C ->
            if p6 then
                { a = (String.length "s54"), b = ({ a = 37, b = "s78" }).b }

            else
                { a = 24, b = "s94" }


v16 =
    (String.length (String.fromInt 70))


v19 : R -> Maybe String -> Maybe String
v19 p17 p18 =
    (Just ("s84" ++ "s32"))


v21 p20 =
    Nothing


v24 : Int -> Bool -> Int
v24 p22 p23 =
    p22


v27 p25 p26 =
    case C of
        A n28 ->
            Nothing

        B s29 ->
            case (A (List.length [])) of
                A n30 ->
                    (Just s29)

                B s31 ->
                    (Just ({ a = 95, b = s29 }).b)

                C ->
                    (v21 { a = 65, b = "s83" })

        C ->
            (Just p26)


v27 p25 p26 =
    case C of
        A n28 ->
            Nothing

        B s29 ->
            case (A (List.length [])) of
                A n30 ->
                    (Just s29)

                B s31 ->
                    (Just ({ a = 95, b = s29 }).b)

                C ->
                    (v21 { a = 65, b = "s83" })

        C ->
            (Just p26)
