-- expect: accept
-- expect-type: v2 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : app:Main.U
-- expect-type: v5 : t0 -> elm/core:String.String
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v2 = elm/core:Maybe.Just ;
-- expect-resolved: v3 = app:Main.B ;
-- expect-resolved: v5 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    (Just ({ a = 9, b = "s24" }).b)


v3 =
    (B ({ a = 69, b = "s53" }).b)


v5 p4 =
    let
        l6 =
            (B (String.fromInt 22))
    in
    if ((List.length []) == (List.length [])) then
        (String.fromInt (String.length "s79"))

    else
        let
            l7 =
                { a = (39 + 69), b = "s53" }
        in
        (String.fromInt 19)


v8 : R
v8 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just "s83") of
                Just x9 ->
                    { a = 50, b = ("s48" ++ x9) }

                Nothing ->
                    { a = (String.length "s8"), b = ({ a = 21, b = "s48" }).b }

        else
            { a = (String.length "s40"), b = ("s18" ++ "s7") }

    else
        { a = (36 + 92), b = (String.fromInt 7) }
