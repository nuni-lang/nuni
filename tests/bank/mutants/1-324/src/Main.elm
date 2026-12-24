-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v5 : elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : t0 -> elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.v1,elm/core:String.length ;
-- expect-resolved: v5 = elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v7 = app:Main.v1,elm/core:List.length,elm/core:List.map ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    { a = (String.length "s6"), b = ("s25" ++ "s44") }


v3 : U -> R
v3 p2 =
    { a = (String.length "s90"), b = (v1).b }


v5 : Bool -> Maybe String
v5 p4_ =
    (Just (String.fromInt 25))


v7 p6 =
    if False then
        (v1).a

    else
        (List.length (List.map (\e8 -> e8) []))
