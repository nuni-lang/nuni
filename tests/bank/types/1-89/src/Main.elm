-- expect: accept
-- expect-type: v11 : elm/core:Basics.Int
-- expect-type: v19 : { t0 | a : number1, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v2 : elm/core:List.List t0 -> elm/core:Basics.Int
-- expect-type: v27 : elm/core:String.String -> app:Main.U -> elm/core:String.String
-- expect-type: v6 : elm/core:Basics.Bool
-- expect-type: v7 : elm/core:String.String
-- expect-resolved: v11 = app:Main.B,app:Main.v2,app:Main.v7,elm/core:Basics.append,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v19 = app:Main.B,app:Main.v11,app:Main.v2,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.eq(elm/core:Basics.add(_,_),_)
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_)) elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v27 = app:Main.v7 ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    if True then
        if ((96 + 51) < 39) then
            if ((56 == 15) && True) then
                18

            else
                (List.length p1)

        else
            case Nothing of
                Just x3 ->
                    ((37 + 5) + (32 + 99))

                Nothing ->
                    ({ a = 78, b = "s72" }).a

    else
        case (B (String.fromInt 73)) of
            A n4 ->
                n4

            B s5 ->
                61

            C ->
                (String.length ({ a = 67, b = "s70" }).b)


v6 : Bool
v6 =
    True


v7 =
    case (Just ("s72" ++ "s28")) of
        Just x8 ->
            case C of
                A n9 ->
                    "s90"

                B s10 ->
                    "s58"

                C ->
                    x8

        Nothing ->
            (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v11 : Int
v11 =
    let
        l12 =
            (B v7)
    in
    case (B "s35") of
        A n13 ->
            case (B (String.fromInt 70)) of
                A n15 ->
                    (List.length (n13 :: []))

                B s16 ->
                    n13

                C ->
                    48

        B s14 ->
            ({ a = 63, b = s14 }).a

        C ->
            case (Just ("s46" ++ v7)) of
                Just x17 ->
                    (v2 [])

                Nothing ->
                    87


v19 p18 =
    let
        l20 =
            case (B (String.fromInt 61)) of
                A n21 ->
                    True

                B s22 ->
                    ((36 + v11) == 24)

                C ->
                    False
    in
    case Nothing of
        Just x23 ->
            case Nothing of
                Just x24 ->
                    { a = 74, b = (p18).b }

                Nothing ->
                    { a = (v2 []), b = "s36" }

        Nothing ->
            { a = (v2 []), b = ({ p18 | a = 43 }).b }


v27 : String -> U -> String
v27 p25 p26 =
    v7
