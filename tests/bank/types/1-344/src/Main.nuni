-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v11 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v14 : t0 -> t1 -> t1
-- expect-type: v15 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v22 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> app:Main.U
-- expect-resolved: v1 = app:Main.B,elm/core:List.cons ; elm/core:List.cons(_,elm/core:List.cons(_,_))
-- expect-resolved: v11 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v14 = ;
-- expect-resolved: v15 = app:Main.C,app:Main.v1,app:Main.v11,app:Main.v3,app:Main.v6,elm/core:Basics.add,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_)
-- expect-resolved: v22 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:String.length ;
-- expect-resolved: v6 = app:Main.B,app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    let
        l2 =
            (B ({ a = 74, b = "s17" }).b)
    in
    (40 :: (27 :: []))


v3 =
    [ 0, (String.length "s14") ]


v6 : List Int -> U -> U
v6 p4 p5 =
    case (Just (String.fromInt 60)) of
        Just x7 ->
            (B x7)

        Nothing ->
            let
                l8 =
                    { a = (List.length v1), b = ("s13" ++ "s16") }
            in
            if ((List.length []) < (93 + 48)) then
                p5

            else
                p5


v11 p9 p10 =
    if (({ a = 39, b = "s90" }).a < (64 + 77)) then
        ((String.length "s20") == 64)

    else
        True


v14 p12 p13 =
    p13


v15 =
    case C of
        A n16 ->
            if (v11 (v6 v3 C) (List.map (\e18 -> 57) v1)) then
                []

            else
                [ n16, n16 ]

        B s17 ->
            let
                l19 =
                    { a = (14 + 21), b = ({ a = 51, b = "s95" }).b }
            in
            if False then
                v1

            else
                v3

        C ->
            case (Just "s47") of
                Just x20 ->
                    [ 36, 77 ]

                Nothing ->
                    v1


v22 p21 =
    let
        l23 =
            ("s44" ++ (String.fromInt 70))
    in
    l23
