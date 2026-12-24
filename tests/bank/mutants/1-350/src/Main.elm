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


v3 : R -> Bool -> Maybe String
v3 p1 p2 =
    (Just (String.fromInt 25))


v5 p4 =
    if False then
        (p4)a.

    else
        (List.length (List.map (\e6 -> e6) []))


v7 =
    let
        l8 =
            ({ a = 91, b = "s88" }).b
    in
    27


v10 : Int -> R
v10 p9 =
    let
        l11 =
            False
    in
    { a = (List.length []), b = ({ a = 93, b = "s48" }).b }


v12 : String
v12 =
    "s45"
