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


v3 : List Int -> Bool -> Int
v3 p1 p2 =
    86


v4 : Maybe String
v4 =
    let
        l5 =
            Nothing
    in
    case C of
        A n6 ->
            case (A (String.length "s14")) of
                A n8 ->
                    l5

                B s9 ->
                    l5

                C ->
                    (Just ({ a = 75, b = "s31" }).b)

        B s7 ->
            case C of
                A n10 ->
                    l5

                B s11 ->
                    Nothing

                C ->
                    (Just s7)

        C ->
            Nothing


v12 : List Int
v12 =
    case C of
        A n13 ->
            let
                l15 =
                    (v3 (n13 :: []) (not True))
            in
            []

        B s14 ->
            let
                l16 =
                    (Just s14)
            in
            let
                l17 =
                    (Just s14)
            in
            []

        C ->
            (List.map (\e18 -> (List.length [])) [])


v19 =
    case v4 of
        Just x20 ->
            (({ a = 32, b = "s70" }).a + (String.length "s6"))

        Nothing ->
            case C of
                A n21 ->
                    n21

                {- c -} B s22 ->
                    69

                C ->
                    (v3 (List.map (\e23 -> 63) v12) False)


v25 p24 =
    case Nothing of
        Just x26 ->
            { a = v19, b = (String.fromInt 15) }

        Nothing ->
            let
                l27 =
                    ((38 + 50) < (v3 [] True))
            in
            { a = 94, b = (String.fromInt v19) }


v28 : Bool
v28 =
    case Nothing of
        Just x29 ->
            (v19 < (v3 [] False))

        Nothing ->
            (not False)


v31 p30 =
    let
        l32 =
            let
                l33 =
                    v12
            in
            if (v19 == ({ p30 | a = v19 }).a) then
                v19

            else
                v19
    in
    Nothing
