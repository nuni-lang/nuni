-- expect: reject types
-- expect-region: 32:17-32:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> Int -> R
v3 p1 p2 =
    if True then
        { a = 13, b = "s64" }

    else
        { a = p2, b = "s94" }


v6 : String -> U -> List Int
v6 p4 p5 =
    []


v8 : Bool -> R
v8 p7 =
    { a = (10 + "x"), b = ({ a = 1, b = "s73" }).b }


v9 : U
v9 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n10 ->
                (B ({ a = n10, b = "s49" }).b)

            B s11 ->
                (B (String.fromInt 29))

            C ->
                (B "s37")

    else
        C


v14 : List Int -> U -> List Int
v14 p12 p13 =
    if (not (95 == 37)) then
        let
            l15 =
                p12
        in
        []

    else
        (19 :: p12)
