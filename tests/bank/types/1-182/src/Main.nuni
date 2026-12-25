-- expect: reject types
-- expect-region: 18:45-18:48
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> R
v2 p1 =
    { a = (List.length []), b = ({ a = (1 + "x"), b = "s73" }).b }


v3 : U
v3 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n4 ->
                (B ({ a = n4, b = "s49" }).b)

            B s5 ->
                (B (String.fromInt 29))

            C ->
                (B "s37")

    else
        C


v8 : List Int -> U -> List Int
v8 p6 p7 =
    if (not (95 == 37)) then
        let
            l9 =
                p6
        in
        []

    else
        (List.map (\e10 -> e10) p6)
