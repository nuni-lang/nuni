-- expect: accept
-- expect-type: v3 : elm/core:String.String -> elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v6 : elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Bool -> app:Main.U
-- expect-resolved: v3 = ;
-- expect-resolved: v6 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v9 = app:Main.B,app:Main.C,app:Main.v6,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Int -> R
v3 p1 p2 =
    { a = 9, b = ({ a = 22, b = "s56" }).b }


v6 : Bool -> Maybe String -> String
v6 p4 p5 =
    (({ a = 21, b = "s72" }).b ++ "s18")


v9 : Int -> Bool -> U
v9 p7 p8 =
    if ((not p8) && (not False)) then
        let
            l10 =
                { a = 95, b = ({ a = 73, b = "s53" }).b }
        in
        case C of
            A n11 ->
                C

            B s12 ->
                (B (s12 ++ s12))

            C ->
                C

    else
        (B (v6 p8 Nothing))
