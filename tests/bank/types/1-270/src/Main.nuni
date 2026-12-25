-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v11 : elm/core:String.String
-- expect-type: v16 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v6 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v11 = app:Main.v9,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v16 = app:Main.B,app:Main.v9,elm/core:Basics.and,elm/core:Basics.eq,elm/core:String.fromInt ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v6 = elm/core:Basics.append,elm/core:List.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v9 = app:Main.v1,elm/core:Basics.and,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.lt(_,_)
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
    case (Just ("s83" ++ "s10")) of
        Just x2 ->
            if True then
                (Just x2)

            else
                (Just x2)

        Nothing ->
            let
                l3 =
                    (({ a = 21, b = "s48" }).a :: (List.map (\e4 -> 5) []))
            in
            if (True && (63 < 66)) then
                Nothing

            else
                (Just "s2")


v6 p5 =
    { a = (List.length []), b = ("s36" ++ "s34") }


v9 p7 p8 =
    case v1 of
        Just x10 ->
            if ((False && p8) && p8) then
                (p7 < (String.length "s24"))

            else
                p8

        Nothing ->
            p8


v11 : String
v11 =
    if (not (45 < 28)) then
        case (Just ("s31" ++ "s26")) of
            Just x12 ->
                ({ a = 89, b = "s16" }).b

            Nothing ->
                (String.fromInt ({ a = 84, b = "s4" }).a)

    else
        if (v9 (String.length "s25") True) then
            let
                l13 =
                    True
            in
            "s2"

        else
            "s45"


v16 p14 p15 =
    if (False && (64 == 77)) then
        ((v9 64 False) && True)

    else
        case (B (String.fromInt 50)) of
            A n17 ->
                True

            B s18 ->
                False

            C ->
                False
