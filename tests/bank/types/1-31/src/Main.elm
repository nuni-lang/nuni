-- expect: accept
-- expect-type: v10 : t0 -> t1 -> number2
-- expect-type: v12 : t0 -> elm/core:String.String
-- expect-type: v13 : app:Main.U
-- expect-type: v16 : t0 -> elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v18 : app:Main.U
-- expect-type: v26 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v3 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v10 = ;
-- expect-resolved: v12 = ;
-- expect-resolved: v13 = app:Main.A ;
-- expect-resolved: v16 = elm/core:Basics.and,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.and(_,_)
-- expect-resolved: v18 = app:Main.B,app:Main.C,app:Main.v12,app:Main.v13,elm/core:Maybe.Just ;
-- expect-resolved: v26 = app:Main.C,app:Main.v10,app:Main.v18,elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.eq(_,_)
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
    case (B "s50") of
        A n4 ->
            ((n4 == n4) && True)

        B s5 ->
            let
                l6 =
                    (not (49 == 89))
            in
            l6

        C ->
            case (Just "s74") of
                Just x7 ->
                    True

                Nothing ->
                    False


v10 p8 p9 =
    80


v12 p11 =
    ({ a = 48, b = "s56" }).b


v13 =
    (A 40)


v16 p14 p15 =
    if (True && True) then
        { a = (List.length []), b = p15 }

    else
        case Nothing of
            Just x17 ->
                { a = (String.length "s14"), b = x17 }

            Nothing ->
                { a = 43, b = ({ a = 89, b = "s31" }).b }


v18 : U
v18 =
    case v13 of
        A n19 ->
            case (B (v12 [])) of
                A n21 ->
                    v13

                B s22 ->
                    C

                C ->
                    C

        B s20 ->
            case (Just s20) of
                Just x23 ->
                    (B "s90")

                Nothing ->
                    C

        C ->
            v13


v26 p24 p25 =
    let
        l27 =
            let
                l28 =
                    C
            in
            "s79"
    in
    ((v10 v18 True) < (v10 v18 True))
