-- expect: accept
-- expect-type: v12 : elm/core:Basics.Bool -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v21 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v27 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : t0 -> t1 -> elm/core:List.List t2
-- expect-type: v31 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v9 : t0 -> t1 -> elm/core:String.String
-- expect-resolved: v12 = app:Main.A,app:Main.v4,app:Main.v9,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v21 = app:Main.B,app:Main.v4,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v27 = elm/core:Basics.append,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = ;
-- expect-resolved: v31 = ;
-- expect-resolved: v4 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v9 = elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.lt,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.and(_,elm/core:Basics.lt(_,_)) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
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
    []


v4 =
    if False then
        (Just ({ a = 4, b = "s49" }).b)

    else
        case C of
            A n5 ->
                (Just "s51")

            B s6 ->
                (Just (s6 ++ "s86"))

            C ->
                (Just ({ a = 15, b = "s9" }).b)


v9 p7 p8 =
    if ((String.length "s63") < (13 + 12)) then
        (String.fromInt 40)

    else
        if (False && (83 < 59)) then
            if False then
                "s37"

            else
                (String.fromInt ({ a = 57, b = p7 }).a)

        else
            "s72"


v12 : Bool -> U -> Maybe String
v12 p10 p11 =
    let
        l13 =
            let
                l14 =
                    { a = (String.length "s54"), b = (String.fromInt 73) }
            in
            let
                l15 =
                    57
            in
            case (A l15) of
                A n16 ->
                    l15

                B s17 ->
                    l15

                C ->
                    l15
    in
    case (Just "s72") of
        Just x18 ->
            v4

        Nothing ->
            if p10 then
                v4

            else
                (Just (v9 "s31" []))


v21 : Maybe String -> U -> Maybe String
v21 p19 p20 =
    case v4 of
        Just x22 ->
            let
                l23 =
                    (B x22)
            in
            case (B "s35") of
                A n24 ->
                    (Just (String.fromInt 70))

                B s25 ->
                    (Just ("s65" ++ s25))

                C ->
                    Nothing

        Nothing ->
            if (not (False && False)) then
                Nothing

            else
                Nothing


v27 p26 =
    case Nothing of
        Just x28 ->
            { a = (String.length x28), b = ({ a = 39, b = "s73" }).b }

        Nothing ->
            { a = (String.length "s44"), b = ("s82" ++ "s50") }


v31 p29 p30 =
    False
