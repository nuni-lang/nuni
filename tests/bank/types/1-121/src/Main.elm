-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v13 : elm/core:Maybe.Maybe t0 -> t1 -> elm/core:Maybe.Maybe t0
-- expect-type: v3 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : elm/core:Basics.Int
-- expect-type: v9 : elm/core:Basics.Int -> t0 -> elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v13 = app:Main.A,app:Main.v4,elm/core:Basics.add,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:List.length ;
-- expect-resolved: v4 = app:Main.C,elm/core:List.length ;
-- expect-resolved: v9 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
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
    ((String.length "s14") == 32)


v3 p2 =
    { a = (List.length []), b = ({ a = 31, b = "s73" }).b }


v4 =
    case C of
        A n5 ->
            ({ a = 63, b = "s97" }).a

        B s6 ->
            51

        C ->
            (List.length [ 4, 70 ])


v9 p7 p8 =
    if (not v1) then
        ({ a = 31, b = "s15" }).a

    else
        case (Just ("s46" ++ "s22")) of
            Just x10 ->
                79

            Nothing ->
                ((List.length []) + p7)


v13 p11 p12 =
    case (A (70 + 19)) of
        A n14 ->
            case (A v4) of
                A n16 ->
                    p11

                B s17 ->
                    Nothing

                C ->
                    Nothing

        B s15 ->
            case (Just ("s58" ++ "s49")) of
                Just x18 ->
                    p11

                Nothing ->
                    p11

        C ->
            Nothing
