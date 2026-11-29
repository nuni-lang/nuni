-- expect: accept
-- expect-type: v11 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U -> app:Main.U
-- expect-type: v14 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v16 : t0 -> elm/core:String.String
-- expect-type: v3 : t0 -> t1 -> t0
-- expect-type: v6 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v7 : app:Main.U
-- expect-type: v8 : number0
-- expect-resolved: v11 = app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
-- expect-resolved: v14 = app:Main.v11,app:Main.v7 ;
-- expect-resolved: v16 = app:Main.v6,app:Main.v7,app:Main.v8,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.eq(_,_)
-- expect-resolved: v3 = ;
-- expect-resolved: v6 = ;
-- expect-resolved: v7 = app:Main.B,app:Main.C,app:Main.v6 ;
-- expect-resolved: v8 = ;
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
    p1


v6 : Bool -> R -> String
v6 p4 p5 =
    "s66"


v7 : U
v7 =
    if False then
        (B (v6 False { a = 82, b = "s38" }))

    else
        C


v8 =
    11


v11 : R -> U -> U
v11 p9 p10 =
    case Nothing of
        Just x12 ->
            (B ("s86" ++ x12))

        Nothing ->
            C


v14 p13 =
    (v11 p13 v7)


v16 p15 =
    let
         l17 =
            (v6 (v8 == 42) { a = 77, b = "s56" })
    in
    case (Just l17) of
        Just x18 ->
            case v7 of
                A n19 ->
                    ({ a = 26, b = "s60" }).b

                B s20 ->
                    (String.fromInt v8)

                C ->
                    (String.fromInt 89)

        Nothing ->
            ({ a = v8, b = "s47" }).b
