-- expect: accept
-- expect-type: v10 : elm/core:Basics.Int -> app:Main.U
-- expect-type: v12 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v14 : t0 -> elm/core:String.String
-- expect-type: v3 : t0 -> t1 -> elm/core:String.String
-- expect-type: v5 : t0 -> elm/core:Basics.Int
-- expect-type: v8 : t0 -> elm/core:String.String
-- expect-resolved: v10 = app:Main.C,elm/core:Basics.and,elm/core:Basics.lt ; elm/core:Basics.and(_,elm/core:Basics.lt(_,_))
-- expect-resolved: v12 = ;
-- expect-resolved: v14 = elm/core:String.fromInt ;
-- expect-resolved: v3 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v5 = app:Main.v3,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v8 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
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
    (String.fromInt (String.length "s89"))


v5 p4 =
    case (Just (v3 p4 86)) of
        Just x6 ->
            (String.length "s31")

        Nothing ->
            80


v8 p7 =
    ((String.fromInt 12) ++ "s18")


v10 : Int -> U
v10 p9 =
    if (False && (59 < p9)) then
        C

    else
        C


v12 : Maybe String -> Bool
v12 p11 =
    True


v14 p13 =
    (String.fromInt 32)
