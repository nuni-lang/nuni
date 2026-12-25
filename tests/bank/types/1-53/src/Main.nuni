-- expect: reject types
-- expect-region: 27:31-27:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> String -> Bool
v3 p1 p2 =
    p1


v5 : Bool -> Bool
v5 p4 =
    p4


v6 =
    [ ({ a = 87, b = ("s5" ++ 1) }).a, (String.length "s76") ]


v9 p7 p8 =
    (p7 :: [ 68, 51 ])
