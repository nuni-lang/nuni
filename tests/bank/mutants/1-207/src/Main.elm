-- expect: reject types
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> List Int -> Maybe String
v3 p1 p2 =
    (Just ({ a = 32, b = "s11" }).b)


v6 : R -> Maybe String -> Maybe String
v6 p4 p5 =
    p5


v7 =
    (v6 (Just "s6") { a = 12, b = "s75" })


v8 =
    { a = 97, b = ("s21" ++ "s21") }


v10 p9 =
    (({ v8 | a = 70 }).a < ({ v8 | a = 61 }).a)
