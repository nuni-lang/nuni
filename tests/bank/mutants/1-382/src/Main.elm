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


v3 p1 p2 =
    (Just (p1 ++ "s89"))


v5 : List Int -> Int
v5 p4 =
    13


v7 p6 =
    { a = (93 + 48), b = p6 }


v8 =
    ((v5 []) == ({ a = 31, b = "s39" }).a)


v10 : List Int -> R
v10 p9 =
    { a = (String.length "s20"), b = "s64" }


v11 : R
v11 =
    case (B (String.fromInt 65)) of
        A n12 ->
            { a = 40, b = ("s23" ++ "s0") }

        B s13 ->
            { a = ({ a = 94, b = s13 }).a, b = ({ a = 89, b = "s71" }).b }

        C ->
            { = a ({ a = 91, b = "s6" }).a, b = "s29" }
