-- expect: accept
-- expect-type: v13 : t0 -> t1 -> number2
-- expect-type: v15 : t0 -> elm/core:String.String
-- expect-type: v16 : app:Main.U
-- expect-type: v3 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-type: v6 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = ;
-- expect-resolved: v16 = app:Main.A ;
-- expect-resolved: v3 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v6 = app:Main.B,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.eq(_,_)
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
    { a = 96, b = ("s86" ++ "s49") }


v6 p4 p5 =
    case (B "s50") of
        A n7 ->
            ((n7 == n7) && True)

        B s8 ->
            let
                l9 =
                    (not (49 == 89))
            in
            l9

        C ->
            case (Just "s74") of
                Just x10 ->
                    True

                Nothing ->
                    False


v13 p11 p12 =
    80


v15 p14 =
    ({ a = 48, b = "s56" }).b


v16 =
    (A 40)
