-- expect: accept
-- expect-type: v10 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v7 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v10 = app:Main.B,app:Main.C,app:Main.v4,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v2 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = elm/core:Maybe.Nothing ;
-- expect-resolved: v7 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> R
v2 p1 =
    { a = (String.length "s73"), b = ("s84" ++ "s32") }


v4 p3 =
    Nothing


v7 : Int -> Bool -> Int
v7 p5 p6 =
    p5


v10 p8 p9 =
    case C of
        A n11 ->
            Nothing

        B s12 ->
            case (B "s92") of
                A n13 ->
                    (Just (String.fromInt 86))

                B s14 ->
                    Nothing

                C ->
                    (Just ({ a = 83, b = "s9" }).b)

        C ->
            (v4 { a = 60, b = "s52" })
