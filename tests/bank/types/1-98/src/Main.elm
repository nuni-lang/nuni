-- expect: accept
-- expect-type: v11 : t0 -> elm/core:Maybe.Maybe t1
-- expect-type: v14 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v3 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-type: v6 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : app:Main.U
-- expect-resolved: v11 = elm/core:Maybe.Nothing ;
-- expect-resolved: v14 = ;
-- expect-resolved: v3 = elm/core:Maybe.Just ;
-- expect-resolved: v4 = ;
-- expect-resolved: v6 = elm/core:String.fromInt ;
-- expect-resolved: v7 = app:Main.A,app:Main.B,app:Main.C,app:Main.v3,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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
    (Just "s30")


v4 : Bool
v4 =
    False


v6 : Int -> R
v6 p5 =
    { a = ({ a = p5, b = "s25" }).a, b = (String.fromInt 92) }


v7 : U
v7 =
    case Nothing of
        Just x8 ->
            C

        Nothing ->
            case (v3 { a = 69, b = "s27" } ("s47" ++ "s65")) of
                Just x9 ->
                    (A (List.length []))

                Nothing ->
                    (B ("s84" ++ "s32"))


v11 p10 =
    Nothing


v14 : Int -> Bool -> Int
v14 p12 p13 =
    p12
