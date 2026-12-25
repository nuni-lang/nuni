-- expect: accept
-- expect-type: v3 : t0 -> t1 -> elm/core:List.List t2
-- expect-type: v5 : t0 -> elm/core:String.String
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v3 = ;
-- expect-resolved: v5 = ;
-- expect-resolved: v8 = elm/core:List.cons,elm/core:List.length ; elm/core:List.cons(_,_)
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


v3 p1 p2 =
    []


v5 p4 =
    "s3"


v8 : R -> Bool -> Int
v8 p6 p7 =
    (List.length (6 :: []))


v9 =
    True
