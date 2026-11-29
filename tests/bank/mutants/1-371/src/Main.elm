-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v5 : elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v7 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v8 : elm/core:String.String
-- expect-resolved: v1 = ;
-- expect-resolved: v5 = elm/core:Basics.add,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v7 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = app:Main.v5,elm/core:Basics.append ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    let
        l2 =
            ({ a = 42, b = "s87" }).a
    in
    True


v5 : List Int -> R -> String
v5 p3 p4 =
    (String.fromInt (92 + 78))


v7 p6 =
    { a = (String.length "s30"), b = ("s1" ++ "s48") }


v8 : 
     String
v8 =
    (({ a = 78, b = "s64" }).b ++ (v5 [] { a = 81, b = "s49" }))
