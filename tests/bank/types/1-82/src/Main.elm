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


v2 : U -> String
v2 p1 =
    if True then
        let
            l3 =
                (String.fromInt (List.length []))
        in
        case C of
            A n4 ->
                (String.fromInt n4)

            B s5 ->
                "s30"

            C ->
                l3

    else
        "s75"


v7 : Int -> R
v7 p6 =
    { a = ({ a = p6, b = "s25" }).a, b = ({ a = (92 + "x"), b = "s37" }).b }


v8 =
    Nothing


v10 p9 =
    (List.map (\e11 -> (List.length [])) (List.map (\e12 -> 76) []))
