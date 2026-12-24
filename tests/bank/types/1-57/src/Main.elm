-- expect: accept
-- expect-type: v11 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-type: v9 : t0 -> t1 -> number2
-- expect-resolved: v11 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = ;
-- expect-resolved: v6 = ;
-- expect-resolved: v9 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Int -> String
v3 p1 p2 =
    "s51"


v6 : List Int -> Bool -> Bool
v6 p4 p5 =
    p5


v9 p7 p8 =
    80


v11 p10 =
    ((String.fromInt 12) ++ "s18")
