-- expect: accept
-- expect-type: v11 : elm/core:String.String -> elm/core:Basics.Bool -> elm/core:String.String
-- expect-type: v13 : { t0 | a : number1 } -> number2
-- expect-type: v2 : elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v5 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v6 : number0
-- expect-type: v7 : elm/core:Basics.Int
-- expect-type: v8 : elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v13 = app:Main.B ;
-- expect-resolved: v2 = elm/core:Basics.add,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v5 = elm/core:Maybe.Nothing ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = app:Main.v6 ;
-- expect-resolved: v8 = elm/core:String.length ;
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
    (String.fromInt (p1 + 14))


v5 p3 p4 =
    Nothing


v6 =
    ({ a = 79, b = "s61" }).a


v7 : Int
v7 =
    v6


v8 : Int
v8 =
    (String.length "s57")


v11 : String -> Bool -> String
v11 p9 p10 =
    (String.fromInt (String.length p9))


v13 p12 =
    let
        l14 =
            let
                l15 =
                    (B "s53")
            in
            { p12 | a = 49 }
    in
    31
