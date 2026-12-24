-- expect: accept
-- expect-type: v10 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v14 : app:Main.U
-- expect-type: v16 : t0 -> elm/core:String.String
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v23 : app:Main.U -> app:Main.U
-- expect-type: v3 : app:Main.U -> app:Main.U -> app:Main.U
-- expect-type: v4 : app:Main.U
-- expect-resolved: v10 = app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.B ;
-- expect-resolved: v16 = app:Main.v14,app:Main.v3,app:Main.v4,elm/core:String.fromInt ;
-- expect-resolved: v19 = app:Main.C,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v23 = app:Main.A,app:Main.B,app:Main.C,app:Main.v14,app:Main.v16,app:Main.v3,app:Main.v4,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v4 = app:Main.A,app:Main.B,app:Main.C,app:Main.v3,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> U -> U
v3 p1 p2 =
    (A (37 + 78))


v4 : U
v4 =
    case (Just ("s17" ++ "s73")) of
        Just x5 ->
            (A 47)

        Nothing ->
            case (v3 (B "s72") C) of
                A n6 ->
                    (v3 (B "s97") C)

                B s7 ->
                    (B s7)

                C ->
                    C


v10 : Maybe String -> R -> Bool
v10 p8 p9 =
    let
        l11 =
            case C of
                A n12 ->
                    "s37"

                B s13 ->
                    ((String.fromInt 10) ++ (String.fromInt 73))

                C ->
                    "s97"
    in
    ((False && False) && True)


v14 =
    (B "s53")


v16 p15 =
    let
        l17 =
            (v3 v14 v4)
    in
    (String.fromInt 80)


v19 p18 =
    let
        l20 =
            case p18 of
                Just x21 ->
                    { a = 53, b = ("s24" ++ x21) }

                Nothing ->
                    { a = ({ a = 82, b = "s65" }).a, b = "s25" }
    in
    C


v23 p22 =
    case (Just (v16 Nothing)) of
        Just x24 ->
            case Nothing of
                Just x25 ->
                    C

                Nothing ->
                    (v3 v4 (A 55))

        Nothing ->
            case (B (String.fromInt 40)) of
                A n26 ->
                    (v3 (v3 p22 v14) (B "s3"))

                B s27 ->
                    C

                C ->
                    v14
