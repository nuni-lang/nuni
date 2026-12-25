-- expect: accept
-- expect-type: v3 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v4 : elm/core:Basics.Bool
-- expect-type: v7 : app:Main.U
-- expect-resolved: v3 = elm/core:Basics.add,elm/core:Basics.lt ; elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v4 = app:Main.C,app:Main.v3,elm/core:Basics.not ;
-- expect-resolved: v7 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b_ : String
    }


v3 p1 p2 =
    (45 < (66 + 29))


v4 : Bool
v4 =
    let
        l5 =
            let
                l6 =
                    ({ a = 28, b = "s56" }).a
            in
            "s42"
    in
    (not (v3 C l5))


v7 =
    (B ("s32" ++ "s99"))
