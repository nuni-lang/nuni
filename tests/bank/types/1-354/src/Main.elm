-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v11 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v13 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v2 : elm/core:List.List number0
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> app:Main.U
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = elm/core:String.fromInt ;
-- expect-resolved: v11 = app:Main.A,app:Main.v2,app:Main.v6 ;
-- expect-resolved: v13 = elm/core:Maybe.Nothing ;
-- expect-resolved: v2 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v6 = app:Main.B,app:Main.v1,elm/core:Basics.eq,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.eq(_,_)
-- expect-resolved: v9 = app:Main.v1,elm/core:String.fromInt ;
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
    { a = 40, b = (String.fromInt 27) }


v2 =
    (18 :: (List.map (\e3 -> 14) []))


v6 : List Int -> U -> U
v6 p4 p5 =
    case (Just (String.fromInt 60)) of
        Just x7 ->
            (B x7)

        Nothing ->
            let
                l8 =
                    { v1 | a = 4 }
            in
            if ((List.length []) == (List.length [])) then
                (B (String.fromInt 53))

            else
                (B "s82")


v9 =
    { a = (v1).a, b = (String.fromInt 64) }


v11 : Maybe String -> U
v11 p10 =
    (v6 v2 (A 49))


v13 p12 =
    Nothing
