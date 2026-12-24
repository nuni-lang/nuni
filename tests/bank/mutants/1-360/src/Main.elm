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


v2 p1 =
    if False then
        (p1).a

    else
        (List.length (List.map (\e3 -> e3) []))


v4 = =
    let
        l5 =
            ({ a = 91, b = "s88" }).b
    in
    27


v7 : Int -> R
v7 p6 =
    let
        l8 =
            False
    in
    { a = (List.length []), b = ({ a = 93, b = "s48" }).b }
