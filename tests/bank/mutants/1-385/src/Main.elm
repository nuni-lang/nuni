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


v3 : List Int -> R -> String
v3 p1 p2 =
    (String.fromInt (92 + 78))


v5 p4 =
    { a = (String.length "s30"), b = ("s1" ++ "s48") }


v6 : String
v6 =
    (({ a = 78, b = "s64" }).b ++ (v3 [] { a = 81, b = "s49" }))


v7 : R
v7 =
    if ((String.length v6) < 47) then
        (v5 C)

    else
        case (A 35) of
            A n8 ->
                { a = (String.length v6), b = v6 }

            B s9 - ->
                { a = (List.length []), b = ({ a = 0, b = "s15" }).b }

            C ->
                { a = ({ a = 38, b = "s82" }).a, b = (v3 [] { a = 66, b = v6 }) }
