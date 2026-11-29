-- expect: reject types
-- expect-region: 26:58-26:59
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
    ((String.length "s89") + 6)


v3 : Bool -> Bool
v3 p2 =
    p2


v4 =
    [ ({ a = v1, b = "s1" }).a, (String.length ("s87" ++ 1)) ]


v7 : Int -> Bool -> U
v7 p5 p6 =
    C


v9 : U -> List Int
v9 p8 =
    v4
