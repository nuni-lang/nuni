-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = elm/core:List.length ;
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = app:Main.v1,app:Main.v2 ;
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
    (List.length [])


v2 : R
v2 =
    { a = (List.length []), b = ("s25" ++ "s44") }


v4 : U -> R
v4 p3 =
    { a = v1, b = (v2).b }
