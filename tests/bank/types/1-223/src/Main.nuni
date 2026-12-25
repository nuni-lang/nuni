-- expect: accept
-- expect-type: v10 : elm/core:String.String
-- expect-type: v12 : { t0 | a : elm/core:Basics.Int } -> app:Main.U
-- expect-type: v2 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v4 : elm/core:List.List t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v9 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v10 = elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v12 = app:Main.A,app:Main.C,app:Main.v10,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v4 = app:Main.C,app:Main.v2,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v9 = app:Main.v2 ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> Int
v2 p1 =
    19


v4 p3 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x5 ->
            case C of
                A n6 ->
                    { a = (v2 { a = 65, b = "s21" }), b = "s97" }

                B s7 ->
                    { a = (String.length "s15"), b = (String.fromInt 70) }

                C ->
                    { a = (80 + 61), b = "s50" }

        Nothing ->
            if ((List.length p3) == 59) then
                { a = 85, b = ("s99" ++ "s91") }

            else
                { a = 42, b = "s27" }


v9 : Bool -> R
v9 p8 =
    { a = (v2 { a = 96, b = "s25" }), b = ({ a = 82, b = "s4" }).b }


v10 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (("s37" ++ "s80") ++ "s16")

        else
            "s68"

    else
        "s26"


v12 p11 =
    if (not (55 < 11)) then
        let
            l13 =
                (List.map (\e14 -> 14) [])
        in
        C

    else
        case (Just v10) of
            Just x15 ->
                (A ({ p11 | a = 4 }).a)

            Nothing ->
                C
