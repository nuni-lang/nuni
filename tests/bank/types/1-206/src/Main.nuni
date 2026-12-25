-- expect: accept
-- expect-type: v1 : app:Main.U
-- expect-type: v11 : app:Main.U -> elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v20 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v21 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : t0 -> elm/core:String.String
-- expect-type: v6 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = app:Main.B ;
-- expect-resolved: v11 = app:Main.A,app:Main.v6,app:Main.v8,elm/core:Basics.add,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v20 = elm/core:String.length ;
-- expect-resolved: v21 = app:Main.v6,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_)
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v6 = app:Main.v3,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v8 = app:Main.v6 ;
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
    (B ({ a = 69, b = "s53" }).b)


v3 p2 =
    let
        l4 =
            (B (String.fromInt 22))
    in
    if ((List.length []) == (List.length [])) then
        (String.fromInt (String.length "s79"))

    else
        let
            l5 =
                { a = (39 + 69), b = "s53" }
        in
        (String.fromInt 19)


v6 : R
v6 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just (v3 Nothing)) of
                Just x7 ->
                    { a = 50, b = ("s48" ++ x7) }

                Nothing ->
                    { a = (String.length "s8"), b = ({ a = 21, b = "s48" }).b }

        else
            { a = (String.length "s40"), b = ("s18" ++ "s7") }

    else
        { a = (36 + 92), b = (String.fromInt 7) }


v8 =
    v6


v11 : U -> Bool -> R
v11 p9 p10 =
    case (A (6 + 64)) of
        A n12 ->
            case p9 of
                A n14 ->
                    v6

                B s15 ->
                    v8

                C ->
                    v6

        B s13 ->
            case (A 38) of
                A n16 ->
                    { a = (String.length s13), b = "s50" }

                B s17 ->
                    { v6 | a = ({ v6 | a = 95 }).a }

                C ->
                    v6

        C ->
            case (Just ("s31" ++ "s26")) of
                Just x18 ->
                    { v6 | a = 27 }

                Nothing ->
                    { a = (v6).a, b = "s13" }


v20 p19 =
    { a = (String.length "s66"), b = "s14" }


v21 : List Int
v21 =
    if False then
        (List.map (\e22 -> (v6).a) (64 :: []))

    else
        (List.map (\e23 -> (String.length "s20")) [])
