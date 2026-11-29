-- expect: reject types
-- expect-region: 19:29-19:30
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
    case (Just "s0") of
        Just x4 ->
            (Just ("s87" ++ 1))

        Nothing ->
            Nothing


v7 : List Int -> List Int -> List Int
v7 p5 p6 =
    ((92 + 78) :: [])


v9 : R -> U
v9 p8 =
    case C of
        A n10 ->
            case (Just "s1") of
                Just x12 ->
                    C

                Nothing ->
                    C

        B s11 ->
            let
                l13 =
                    C
            in
            case (v3 ("s93" ++ s11) False) of
                Just x14 ->
                    l13

                Nothing ->
                    (B ("s20" ++ "s87"))

        C ->
            case Nothing of
                Just x15 ->
                    (A (List.length []))

                Nothing ->
                    (B ("s12" ++ "s61"))


v16 =
    False


v19 : String -> Maybe String -> List Int
v19 p17 p18 =
    case (A ({ a = 23, b = "s75" }).a) of
        A n20 ->
            (v7 (v7 [] []) (v7 [] []))

        B s21 ->
            case (v9 { a = 52, b = p17 }) of
                A n22 ->
                    ((String.length p17) :: (List.map (\e24 -> 73) []))

                B s23 ->
                    []

                C ->
                    (v7 [] [ 49, 3 ])

        C ->
            if v16 then
                [ (List.length []), 76 ]

            else
                (v7 (17 :: []) [ 19, 97 ])


v26 : Bool -> String
v26 p25 =
    "s62"
