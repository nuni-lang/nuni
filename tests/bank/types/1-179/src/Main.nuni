-- expect: reject types
-- expect-region: 23:17-23:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> U
v2 p1 =
    (A (List.length []))


v4 : Int -> R
v4 p3 =
    { a = (14 + "x"), b = ({ a = 18, b = "s50" }).b }


v6 p5 =
    ((52 == 41) && (True && False))
