-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v14 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v18 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v19 : app:Main.U
-- expect-type: v21 : t0 -> app:Main.U
-- expect-type: v5 : elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v11 = ;
-- expect-resolved: v14 = app:Main.B,app:Main.v5,elm/core:Basics.add,elm/core:Basics.eq,elm/core:String.fromInt ; elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v18 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v19 = app:Main.B,app:Main.v1,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v21 = app:Main.C,app:Main.v11,app:Main.v14,app:Main.v19,elm/core:List.map ;
-- expect-resolved: v5 = app:Main.B,app:Main.v1,elm/core:Basics.add,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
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
    case (Just ("s72" ++ "s28")) of
        Just x2 ->
            case C of
                A n3 ->
                    "s90"

                B s4 ->
                    "s58"

                C ->
                    x2

        Nothing ->
            (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v5 : Int
v5 =
    let
        l6 =
            (B v1)
    in
    case (B "s35") of
        A n7 ->
            case (B (String.fromInt 70)) of
                A n9 ->
                    (String.length (String.fromInt n7))

                B s10 ->
                    n7

                C ->
                    48

        B s8 ->
            (({ a = 63, b = s8 }).a + 47)

        C ->
            ((List.length []) + 21)


v11 : List Int
v11 =
    []


v14 p12 p13 =
    let
        l15 =
            case (B (String.fromInt 61)) of
                A n16 ->
                    True

                B s17 ->
                    (v5 == (36 + v5))

                C ->
                    False
    in
    False


v18 : Maybe String
v18 =
    (Just ("s74" ++ "s86"))


v19 =
    (B (v1 ++ "s36"))


v21 p20 =
    if (v14 (List.map (\e22 -> 2) v11) { a = 86, b = "s14" }) then
        v19

    else
        if True then
            C

        else
            C
