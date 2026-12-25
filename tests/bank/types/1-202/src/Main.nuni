-- expect: accept
-- expect-type: v10 : elm/core:Basics.Int
-- expect-type: v3 : app:Main.U -> t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v8 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v10 = elm/core:List.length ;
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    let
        l4 =
            (String.length ({ a = 69, b = "s53" }).b)
    in
    case p1 of
        A n5 ->
            let
                l7 =
                    (B "s37")
            in
            { a = 84, b = ("s60" ++ "s86") }

        B s6 ->
            { a = (String.length "s71"), b = s6 }

        C ->
            { a = l4, b = ({ a = 25, b = "s19" }).b }


v8 : R
v8 =
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just ("s83" ++ "s10")) of
                Just x9 ->
                    { a = 30, b = ("s48" ++ x9) }

                Nothing ->
                    { a = (55 + 77), b = ({ a = 48, b = "s41" }).b }

        else
            { a = 18, b = ("s18" ++ "s7") }

    else
        { a = (36 + 92), b = (String.fromInt 65) }


v10 =
    (List.length [])
