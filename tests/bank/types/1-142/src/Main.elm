-- expect: accept
-- expect-type: v12 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v14 : elm/core:Basics.Bool -> app:Main.U
-- expect-type: v16 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:String.String
-- expect-type: v6 : t0 -> t1 -> t0
-- expect-type: v8 : t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v12 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.B ;
-- expect-resolved: v16 = app:Main.B,app:Main.v6,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v3 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v6 = ;
-- expect-resolved: v8 = elm/core:Basics.append,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> String -> String
v3 p1 p2 =
    (({ a = 73, b = "s16" }).b ++ p2)


v6 p4 p5 =
    p4


v8 p7 =
    let
        l9 =
            case (Just ({ a = 62, b = "s57" }).b) of
                Just x10 ->
                    Nothing

                Nothing ->
                    (Just ("s90" ++ "s92"))
    in
    ((String.length "s73") :: [])


v12 p11 =
    (Just ("s24" ++ "s57"))


v14 : Bool -> U
v14 p13 =
    (B "s53")


v16 p15 =
    let
        l17 =
            (B ("s16" ++ "s68"))
    in
    if (not (not True)) then
        if (False && (38 == 58)) then
            "s69"

        else
            ({ a = 25, b = "s19" }).b

    else
        if True then
            if ((66 < 25) && (33 < 22)) then
                (v6 (String.fromInt 27) "s10")

            else
                "s50"

        else
            (("s8" ++ "s20") ++ ({ a = 55, b = "s77" }).b)
