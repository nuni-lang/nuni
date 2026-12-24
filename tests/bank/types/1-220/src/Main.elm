-- expect: accept
-- expect-type: v13 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v16 : t0 -> { t1 | a : number2, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v2 : { t0 | a : number1 } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v20 : elm/core:Basics.Bool
-- expect-type: v22 : t0 -> app:Main.U
-- expect-resolved: v13 = ;
-- expect-resolved: v16 = app:Main.B,app:Main.v2,elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v2 = app:Main.A,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v20 = ;
-- expect-resolved: v22 = app:Main.C ;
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
    case C of
        A n3 ->
            case (A 84) of
                A n5 ->
                    (Just "s60")

                B s6 ->
                    (Just "s16")

                C ->
                    (Just "s79")

        B s4 ->
            let
                l7 =
                    { p1 | a = ({ p1 | a = 95 }).a }
            in
            case (A 20) of
                A n8 ->
                    (Just (String.fromInt 66))

                B s9 ->
                    (Just s9)

                C ->
                    (Just s4)

        C ->
            case (Just ("s83" ++ "s10")) of
                Just x10 ->
                    Nothing

                Nothing ->
                    Nothing


v13 : Maybe String -> Maybe String -> Int
v13 p11 p12 =
    8


v16 p14 p15 =
    case (B ({ p15 | a = 40 }).b) of
        A n17 ->
            case (v2 { a = 44, b = "s36" }) of
                Just x19 ->
                    "s67"

                Nothing ->
                    (String.fromInt n17)

        B s18 ->
            s18

        C ->
            (String.fromInt (String.length "s6"))


v20 =
    True


v22 p21 =
    C
