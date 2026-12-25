-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v2 : app:Main.U
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : app:Main.U -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.A,elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v4 = app:Main.v1,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v7 = app:Main.v4 ;
-- expect-resolved: v8 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_)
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
    { a = 15, b = ("s28" ++ "s42") }


v2 : U
v2 =
    let
        l3 =
            ((String.length "s89") == 6)
    in
    (A (String.length "s95"))


v4 : List Int
v4 =
    case (Just (v1).b) of
        Just x5 ->
            [ (String.length "s75"), ({ a = 63, b = "s56" }).a ]

        Nothing ->
            []


v7 : U -> List Int
v7 p6 =
    v4


v8 =
    if ((56 == 15) && True) then
        (Just (String.fromInt 94))

    else
        Nothing
