-- expect: accept
-- expect-type: v12 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v16 : t0 -> t1 -> elm/core:Maybe.Maybe t2
-- expect-type: v19 : t0 -> app:Main.U
-- expect-type: v2 : elm/core:String.String -> app:Main.U
-- expect-type: v21 : t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v26 : elm/core:Basics.Bool
-- expect-type: v7 : elm/core:String.String
-- expect-resolved: v12 = elm/core:Maybe.Just ;
-- expect-resolved: v16 = app:Main.C,elm/core:Maybe.Nothing ;
-- expect-resolved: v19 = app:Main.C ;
-- expect-resolved: v2 = app:Main.A,app:Main.B,app:Main.C,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v21 = app:Main.A,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.and(_,_) elm/core:Basics.eq(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v26 = app:Main.C,elm/core:Basics.and,elm/core:Basics.eq ; elm/core:Basics.and(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v7 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> U
v2 p1 =
    case (A (String.length "s5")) of
        A n3 ->
            C

        B s4 ->
            C

        C ->
            case (B (String.fromInt 13)) of
                A n5 ->
                    (A n5)

                B s6 ->
                    C

                C ->
                    C


v7 =
    case (Just "s37") of
        Just x8 ->
            x8

        Nothing ->
            case C of
                A n9 ->
                    "s81"

                B s10 ->
                    ((String.fromInt 73) ++ ("s20" ++ "s87"))

                C ->
                    (("s97" ++ "s50") ++ ("s35" ++ "s98"))


v12 p11 =
    let
        l13 =
            5
    in
    (Just "s77")


v16 p14 p15 =
    let
        l17 =
            C
    in
    Nothing


v19 p18 =
    C


v21 p20 =
    case (A (35 + 17)) of
        A n22 ->
            let
                l24 =
                    C
            in
            if (not (73 == n22)) then
                []

            else
                []

        B s23 ->
            (49 :: (List.map (\e25 -> 54) []))

        C ->
            if (True && False) then
                []

            else
                [ (String.length "s92"), (6 + 44) ]


v26 : Bool
v26 =
    case C of
        A n27 ->
            if False then
                (16 == n27)

            else
                False

        B s28 ->
            True

        C ->
            (False && True)
