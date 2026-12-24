-- expect: reject types
-- expect-region: 17:30-17:31
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    ({ a = 95, b = ("s42" ++ 1) }).b


v6 p4 p5 =
    (87 + (5 + 76))


v8 p7 =
    (p7).b


v11 : Maybe String -> List Int -> Maybe String
v11 p9 p10 =
    if True then
        (Just "s37")

    else
        p9


v12 : U
v12 =
    (B "s82")


v14 p13 =
    8
