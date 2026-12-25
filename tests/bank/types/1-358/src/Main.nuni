-- expect: reject types
-- expect-region: 43:15-43:16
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
    let
        l3 =
            [ ({ a = 80, b = "s18" }).a, ({ a = 9, b = "s14" }).a ]
    in
    l3


v4 =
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
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v9 : String
v9 =
    ("s45" ++ 1)
