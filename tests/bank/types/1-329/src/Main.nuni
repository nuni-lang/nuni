-- expect: reject types
-- expect-region: 18:12-18:13
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> String -> String
v3 p1 p2 =
    (p2 ++ 1)


v4 : Maybe String
v4 =
    Nothing


v7 p5 p6 =
    (List.map (\e8 -> (List.length [])) (55 :: []))


v9 : Maybe String
v9 =
    v4


v10 : Bool
v10 =
    let
        l11 =
            (v7 (23 == 0) (B "s42"))
    in
    let
        l12 =
            { a = (List.length []), b = (v3 { a = 37, b = "s68" } "s5") }
    in
    True


v14 p13 =
    { a = (String.length "s30"), b = ("s1" ++ "s48") }
