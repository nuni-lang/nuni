-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> { a : elm/core:Basics.Int, b : t0 }
-- expect-type: v6 : elm/core:String.String -> elm/core:String.String
-- expect-type: v7 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v10 = app:Main.v7 ;
-- expect-resolved: v3 = elm/core:List.length ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:Basics.eq(_,elm/core:Basics.add(_,_)) elm/core:List.cons(_,_)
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
    let
        l4 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = l4, b = "s48" }).a, b = ({ a = 64, b = p1 }).b }


v6 : String -> String
v6 p5 =
    p5


v7 : List Int
v7 =
    if (68 == (26 + 41)) then
        (List.map (\e8 -> (List.length [])) (55 :: []))

    else
        []


v10 : Bool -> List Int
v10 p9 =
    v7
