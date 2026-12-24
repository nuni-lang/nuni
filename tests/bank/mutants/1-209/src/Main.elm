-- expect: reject names
-- expect-region: 44:6-44:9
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> List Int
v2 p1 =
    ((List.length []) :: (6 :: []))


v5 p3 p4 =
    p4


v7 p6 =
    Nothing


v8 =
    (v5 (v7 21) { a = 80, b = "s97" })


v10 p9 =
    { a = (String.length "s55"), b = (String.fromInt 80) }


v11 : Bool
v11 =
    (79 < (List.length []))


v14 : U -> Int -> Bool
v14 p12 p13_ =
    (p13 < 94)
