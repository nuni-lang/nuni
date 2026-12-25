-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v10 : t0 -> elm/core:String.String
-- expect-type: v12 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v10 = elm/core:String.fromInt ;
-- expect-resolved: v12 = app:Main.A,app:Main.C,app:Main.v1,app:Main.v10,app:Main.v4,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v4 = app:Main.B,app:Main.C,app:Main.v1,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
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
    (("s3" ++ "s2") ++ "s51")


v4 p2 p3 =
    case C of
        A n5 ->
            Nothing

        B s6 ->
            case (B "s92") of
                A n7 ->
                    (Just ({ a = 73, b = v1 }).b)

                B s8 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v10 p9 =
    (String.fromInt 87)


v12 p11 =
    case C of
        A n13 ->
            case (A 84) of
                A n15 ->
                    (v4 [ 16, 37 ] ("s24" ++ v1))

                B s16 ->
                    Nothing

                C ->
                    (Just (v10 v1))

        B s14 ->
            if ((List.length []) < (List.length [])) then
                (Just "s22")

            else
                (v4 (64 :: []) v1)

        C ->
            if True then
                (Just "s48")

            else
                Nothing
