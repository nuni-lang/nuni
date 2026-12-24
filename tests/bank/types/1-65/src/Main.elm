-- expect: accept
-- expect-type: v3 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-type: v6 : t0 -> t1 -> number2
-- expect-type: v8 : t0 -> elm/core:String.String
-- expect-type: v9 : app:Main.U
-- expect-resolved: v3 = ;
-- expect-resolved: v6 = ;
-- expect-resolved: v8 = ;
-- expect-resolved: v9 = app:Main.A ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> Bool -> Bool
v3 p1 p2 =
    p2


v6 p4 p5 =
    80


v8 p7 =
    ({ a = 48, b = "s56" }).b


v9 =
    (A 40)
