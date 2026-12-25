-- expect: reject types
-- expect-region: 31:23-31:26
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
    case (Just ("s26" ++ "s91")) of
        Just x2 ->
            (({ a = 42, b = "s4" }).a == 66)

        Nothing ->
            ((87 + 37) < (String.length "s76"))


v4 p3 =
    ({ a = 30, b = "s4" }).b


v5 =
    if v1 then
        (({ a = (78 + "x"), b = "s64" }).b ++ (v4 { a = 81, b = "s49" }))

    else
        "s82"


v7 p6 =
    8


v9 : R -> R
v9 p8 =
    p8


v12 : Maybe String -> R -> Int
v12 p10 p11 =
    (p11).a


v14 : Int -> Int
v14 p13 =
    (List.length (23 :: []))
