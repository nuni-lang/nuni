-- expect: accept
-- expect-type: v11 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v12 : elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v4 : number0
-- expect-type: v5 : elm/core:Basics.Int
-- expect-type: v6 : elm/core:Basics.Int
-- expect-type: v9 : elm/core:String.String -> elm/core:Basics.Bool -> elm/core:String.String
-- expect-resolved: v11 = app:Main.v9,elm/core:Maybe.Just ;
-- expect-resolved: v12 = app:Main.v5,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v3 = elm/core:Maybe.Nothing ;
-- expect-resolved: v4 = ;
-- expect-resolved: v5 = app:Main.v4 ;
-- expect-resolved: v6 = elm/core:String.length ;
-- expect-resolved: v9 = elm/core:String.fromInt,elm/core:String.length ;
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
    Nothing


v4 =
    ({ a = 79, b = "s61" }).a


v5 : Int
v5 =
    v4


v6 : Int
v6 =
    (String.length "s57")


v9 : String -> Bool -> String
v9 p7 p8 =
    (String.fromInt (String.length "s86"))


v11 p10 =
    (Just (v9 "s57" False))


v12 : Int
v12 =
    (String.length (String.fromInt v5))
