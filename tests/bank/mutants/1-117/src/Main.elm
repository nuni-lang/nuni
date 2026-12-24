-- expect: reject syntax
-- expect-region: 68:2-68:3
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> Bool -> Maybe String
v3 p1 p2 =
    case (A (37 + 5)) of
        A n4 ->
            case Nothing of
                Just x6 ->
                    Nothing

                Nothing ->
                    (Just ("s43" ++ "s78"))

        B s5 ->
            (Just ({ a = 31, b = "s71" }).b)

        C ->
            Nothing


v7 =
    case (B "s70") of
        A n8 ->
            []

        B s9 ->
            []

        C ->
            let
                l10 =
                    (List.length [ 4, 70 ])
            in
            (List.map (\e11 -> l10) (List.map (\e12 -> l10) []))


v13 : Int
v13 =
    case (Just "s0") of
        Just x14 ->
            let
                l15 =
                    (Just x14)
            in
            28

        Nothing ->
            let
                l16 =
                    (A (List.length v7))
            in
            case (B "s24") of
                A n17 ->
                    36
 B s18 ->
                    (String.length (String.fromInt 11))

                C ->
                    (List.length (6 :: []))


v21 p19 p20 =
    p20


v23 p22 =
    Nothing


v24 =
    (v21 (v23 65) (v21 Nothing { a = 45, b = "s45" }))
