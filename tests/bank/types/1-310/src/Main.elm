-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v13 : t0 -> t1 -> t1
-- expect-type: v14 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : elm/core:Basics.Int
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.and ; elm/core:Basics.and(elm/core:Basics.and(_,_),_)
-- expect-resolved: v13 = ;
-- expect-resolved: v14 = app:Main.C,app:Main.v1,app:Main.v2,app:Main.v3,app:Main.v6,elm/core:Basics.add,elm/core:Basics.and,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:Basics.and(_,_)
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v3 = app:Main.B,app:Main.v1,app:Main.v2,elm/core:Basics.and,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v6 = app:Main.A,app:Main.v1,app:Main.v3,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    ((False && False) && True)


v2 : R
v2 =
    { a = (String.length "s70"), b = ({ a = 73, b = "s34" }).b }


v3 : Int
v3 =
    if ((False && v1) && v1) then
        case (B ("s38" ++ "s87")) of
            A n4 ->
                n4

            B s5 ->
                (String.length s5)

            C ->
                (List.length (80 :: []))

    else
        (v2).a


v6 =
    if False then
        let
            l7 =
                ((List.length []) < 16)
        in
        case (A v3) of
            A n8 ->
                True

            B s9 ->
                (v3 < (String.length "s66"))

            C ->
                True

    else
        let
            l10 =
                (Just ("s3" ++ "s17"))
        in
        if (v1 && (89 == 32)) then
            v1

        else
            v1


v13 p11 p12 =
    p12


v14 =
    case C of
        A n15 ->
            if v1 then
                [ n15, (57 + v3) ]

            else
                []

        B s16 ->
            (List.map (\e17 -> 4) (List.map (\e18 -> e18) []))

        C ->
            let
                l19 =
                    { v2 | a = 28 }
            in
            if (v6 && v1) then
                []

            else
                []
