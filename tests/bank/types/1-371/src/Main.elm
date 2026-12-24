-- expect: reject types
-- expect-region: 22:19-22:22
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (({ a = 42, b = "s87" }).a == (List.length []))


v4 : List Int -> List Int -> List Int
v4 p2 p3 =
    ((5 :: []) ++ "x")


v6 p5 =
    ({ a = 30, b = "s4" }).b


v7 =
    if v1 then
        (({ a = 78, b = "s64" }).b ++ (v6 { a = 81, b = "s49" }))

    else
        "s82"


v9 p8 =
    8


v11 : R -> R
v11 p10 =
    p10


v14 : Maybe String -> R -> Int
v14 p12 p13 =
    (p13).a
