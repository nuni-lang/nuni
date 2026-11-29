-- expect: reject types
-- expect-region: 40:11-40:14
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> Int
v2 p1 =
    ({ a = 1, b = "s45" }).a


v4 : String -> R
v4 p3 =
    { a = (List.length []), b = (p3 ++ p3) }


v6 p5 =
    (89 + (String.length "s7"))


v7 : String
v7 =
    "s13"


v9 p8 =
    { a = (93 + 48), b = v7 }


v10 =
    ((3 + "x") == 16)
