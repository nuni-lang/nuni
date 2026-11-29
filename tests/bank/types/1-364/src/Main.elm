-- expect: accept
-- expect-type: v1 : elm/core:List.List number0
-- expect-type: v10 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v13 : t0 -> t1 -> t1
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> app:Main.U
-- expect-resolved: v1 = elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v10 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v13 = ;
-- expect-resolved: v14 = app:Main.C,app:Main.v1,app:Main.v10,app:Main.v5,elm/core:Basics.add,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_)
-- expect-resolved: v5 = app:Main.B,app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    (18 :: (List.map (\e2 -> 14) []))


v5 : List Int -> U -> U
v5 p3 p4 =
    case (Just (String.fromInt 60)) of
        Just x6 ->
            (B x6)

        Nothing ->
            let
                l7 =
                    { a = (List.length v1), b = ("s13" ++ "s16") }
            in
            if ((List.length []) < (93 + 48)) then
                p4

            else
                p4


v10 p8 p9 =
    if (({ a = 39, b = "s90" }).a < (64 + 77)) then
        ((String.length "s20") == 64)

    else
        True


v13 p11 p12 =
    p12


v14 =
    case C of
        A n15 ->
            if (v10 (v5 v1 C) (List.map (\e17 -> 57) v1)) then
                []

            else
                [ n15, n15 ]

        B s16 ->
            let
                l18 =
                    { a = (14 + 21), b = ({ a = 51, b = "s95" }).b }
            in
            if False then
                v1

            else
                v1

        C ->
            case (Just "s47") of
                Just x19 ->
                    [ 36, 77 ]

                Nothing ->
                    v1
