-- expect: accept
-- expect-type: v2 : app:Main.U -> elm/core:Basics.Int
-- expect-type: v5 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v6 : elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:List.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v5 = elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = app:Main.C,app:Main.v2 ;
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


v2 : U -> Int
v2 p1 =
    (47 + (List.length []))


v5 p3 p4 =
    Nothing


v6 =
    (v2 C)


v9 : Int -> Bool -> Int
v9 p7 p8 =
    p7
