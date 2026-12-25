-- expect: reject types
-- expect-region: 34:25-34:26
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
    (({ p1 | a = 15 }).a + 42)


v5 : Int -> List Int
v5 p4 =
    []


v6 =
    False


v9 : U -> Bool -> Bool
v9 p7 p8 =
    if ((41 == 54) && (False && p8)) then
        case C of
            A n10 ->
                ((v6 && 1) && v6)

            B s11 ->
                v6

            C ->
                p8

    else
        case (Just ("s72" ++ "s28")) of
            Just x12 ->
                v6

            Nothing ->
                (not p8)
