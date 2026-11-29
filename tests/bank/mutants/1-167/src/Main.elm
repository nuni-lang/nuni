-- expect: accept
-- expect-type: v2 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v3 : { a : number0, b : elm/core:String.String }
-- expect-type: v5 : t0 -> elm/core:Basics.Bool
-- expect-type: v8 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-resolved: v2 = elm/core:Maybe.Nothing ;
-- expect-resolved: v3 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v5 = app:Main.v3,elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v8 = app:Main.C,app:Main.v3,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.eq ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.eq(elm/core:Basics.add(_,_),_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type 
   alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    Nothing


v3 =
    { a = 97, b = ("s21" ++ "s21") }


v5 p4 =
    (({ v3 | a = 70 }).a < ({ v3 | a = 61 }).a)


v8 p6 p7 =
    if ((59 + 78) == 85) then
        { a = 66, b = ("s27" ++ "s42") }

    else
        case C of
            A n9 ->
                v3

            B s10 ->
                { a = (25 + 27), b = (s10 ++ "s36") }

            C ->
                { a = 60, b = ("s70" ++ "s76") }
