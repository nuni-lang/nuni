-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v2 : elm/core:Basics.Int
-- expect-type: v5 : elm/core:String.String -> elm/core:Basics.Bool -> elm/core:String.String
-- expect-type: v7 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = elm/core:List.length ;
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v5 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v7 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    (List.length [])


v2 : Int
v2 =
    (String.length "s57")


v5 : String -> Bool -> String
v5 p3 p4 =
    (String.fromInt (String.length "s86"))


v7 p6 =
    (Just ("s24" ++ "s57"))
