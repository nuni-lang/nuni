-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v10 : elm/core:String.String -> app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int -> elm/core:String.String
-- expect-resolved: v1 = ;
-- expect-resolved: v10 = app:Main.v7,elm/core:List.length ;
-- expect-resolved: v4 = app:Main.v1,elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = ;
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
    "s42"


v4 : R -> List Int -> Int
v4 p2 p3 =
    (String.length ("s91" ++ v1))


v7 : R -> List Int -> String
v7 p5 p6 =
    "s44"


v10 : String -> U -> R
v10 p8 p9 =
    { a = (List.length []), b = (v7 { a = 6, b = "s13" } []) }
