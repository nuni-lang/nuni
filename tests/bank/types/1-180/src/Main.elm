-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v13 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v16 : app:Main.U -> elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:String.String -> t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v6 : app:Main.U
-- expect-type: v8 : t0 -> elm/core:String.String
-- expect-resolved: v11 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v13 = app:Main.v11 ;
-- expect-resolved: v16 = app:Main.A,app:Main.v11,app:Main.v13,app:Main.v8,elm/core:Basics.add,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v6 = app:Main.B ;
-- expect-resolved: v8 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.eq(_,_)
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
    case C of
        A n4 ->
            (Just (String.fromInt 1))

        B s5 ->
            Nothing

        C ->
            (Just ({ a = 95, b = p1 }).b)


v6 =
    (B ({ a = 69, b = "s53" }).b)


v8 p7 =
    let
        l9 =
            (B (String.fromInt 22))
    in
    if ((List.length []) == (List.length [])) then
        (String.fromInt (String.length "s79"))

    else
        let
            l10 =
                { a = (39 + 69), b = "s53" }
        in
        (String.fromInt 19)


v11 : R
v11 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just "s83") of
                Just x12 ->
                    { a = 50, b = ("s48" ++ x12) }

                Nothing ->
                    { a = (String.length "s8"), b = ({ a = 21, b = "s48" }).b }

        else
            { a = (String.length "s40"), b = ("s18" ++ "s7") }

    else
        { a = (36 + 92), b = (String.fromInt 7) }


v13 =
    v11


v16 : U -> Bool -> R
v16 p14 p15 =
    case (A (6 + 64)) of
        A n17 ->
            case p14 of
                A n19 ->
                    v11

                B s20 ->
                    v13

                C ->
                    v11

        B s18 ->
            case (A 38) of
                A n21 ->
                    { a = (String.length s18), b = "s50" }

                B s22 ->
                    { v11 | a = ({ v11 | a = 95 }).a }

                C ->
                    v11

        C ->
            case (Just (v8 Nothing)) of
                Just x23 ->
                    { a = (List.length []), b = "s16" }

                Nothing ->
                    { v13 | a = 4 }
