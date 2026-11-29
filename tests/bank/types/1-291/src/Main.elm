-- expect: accept
-- expect-type: v10 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v13 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : t0 -> t0
-- expect-type: v5 : t0 -> t1 -> { a : elm/core:Basics.Int, b : t0 }
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String -> elm/core:String.String
-- expect-resolved: v10 = elm/core:Maybe.Nothing ;
-- expect-resolved: v13 = elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = elm/core:List.length ;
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


v2 p1 =
    p1


v5 p3 p4 =
    let
        l6 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = l6, b = "s48" }).a, b = ({ a = 2, b = p3 }).b }


v9 : R -> String -> String
v9 p7 p8 =
    p8


v10 : Maybe String
v10 =
    Nothing


v13 p11 p12 =
    (List.map (\e14 -> (List.length [])) (55 :: []))
