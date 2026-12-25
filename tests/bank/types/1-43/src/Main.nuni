-- expect: reject types
-- expect-region: 29:19-29:22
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
        if False then
            (List.length (List.map (\e3 -> e3) []))

        else
            (String.length ({ a = 70, b = "s81" }).b)

    else
        28


v4 =
    [ ({ a = (5 + "x"), b = "s80" }).a, ({ a = 13, b = "s87" }).a ]


v7 : Int -> Bool -> U
v7 p5 p6 =
    C


v9 : U -> List Int
v9 p8 =
    v4
