-- expect: accept
-- expect-type: v2 : t0 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v7 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : app:Main.U
-- expect-resolved: v2 = elm/core:Basics.lt,elm/core:List.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v4 = ;
-- expect-resolved: v7 = elm/core:Maybe.Just ;
-- expect-resolved: v8 = app:Main.A ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    (({ a = 39, b = "s92" }).a < (List.length []))


v4 : List Int -> String
v4 p3 =
    "s82"


v7 p5 p6 =
    (Just "s41")


v8 : U
v8 =
    (A 99)
