-- expect: reject types
-- expect-region: 26:58-26:61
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
    False


v4 : List Int
v4 =
    let
        l5 =
            (({ a = 96, b = "s70" }).a + (String.length "s14"))
    in
    (List.map (\e6 -> (l5 + e6)) (List.map (\e7 -> (e7 + "x")) []))


v10 : Int -> Int -> Bool
v10 p8 p9 =
    (v3 (Just "s99") (A 21))


v11 =
    case (Just ({ a = 40, b = "s90" }).b) of
        Just x12 ->
            if ((String.length "s86") == 86) then
                (B (String.fromInt 95))

            else
                C

        Nothing ->
            (B ("s60" ++ "s65"))
