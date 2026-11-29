-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v4 : t0 -> t1 -> elm/core:String.String
-- expect-type: v6 : elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-type: v7 : elm/core:List.List number0
-- expect-resolved: v1 = ;
-- expect-resolved: v4 = app:Main.v1 ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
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
    "s28"


v4 p2 p3 =
    ({ a = p3, b = v1 }).b


v6 : Bool -> Bool
v6 p5 =
    p5


v7 =
    [ ({ a = 87 }).a, (75 + 13) ]
