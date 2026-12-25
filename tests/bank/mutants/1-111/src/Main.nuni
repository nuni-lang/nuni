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


v1 : R
v1 =
    { a = (List.length []), b = ("s57" ++ "s2") }


v3 p2 =
    (v1).b


v5 p4 =
    { v1 | a = ({ a = 78, b = "s81" }). }


v6 =
    case (B "s70") of
        A n7 ->
            []

        B s8 ->
            []

        C ->
            let
                l9 =
                    (List.length [ 4, 70 ])
            in
            (List.map (\e10 -> l9) (List.map (\e11 -> l9) []))
