-- expect: reject types
-- expect-region: 39:55-39:58
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> R -> R
v3 p1 p2 =
    { p2 | a = (70 + 41) }


v6 : R -> Int -> Maybe String
v6 p4 p5 =
    case (A 41) of
        A n7 ->
            (Just ({ p4 | a = 55 }).b)

        B s8 ->
            Nothing

        C ->
            (Just ("s55" ++ "s14"))


v9 =
    case (Just "s26") of
        Just x10 ->
            let
                l11 =
                    (({ a = 42, b = "s4" }).a + (30 + "x"))
            in
            (not (l11 == 68))

        Nothing ->
            case (A (List.length [])) of
                A n12 ->
                    ((List.length []) == n12)

                B s13 ->
                    (1 == 4)

                C ->
                    True


v15 p14 =
    (List.length (p14 :: []))
