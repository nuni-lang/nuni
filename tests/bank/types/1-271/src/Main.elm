-- expect: accept
-- expect-type: v13 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v18 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v4 : app:Main.U
-- expect-type: v5 : elm/core:String.String
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-resolved: v13 = elm/core:List.map ;
-- expect-resolved: v18 = elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.A ;
-- expect-resolved: v4 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v5 = elm/core:Basics.append ; elm/core:Basics.append(elm/core:Basics.append(_,_),elm/core:Basics.append(_,_))
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_)) elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> U
v3 p1 p2 =
    (A 41)


v4 : U
v4 =
    (B ("s62" ++ "s66"))


v5 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))


v8 : List Int -> Bool -> Int
v8 p6 p7 =
    let
        l9 =
            (Just (String.fromInt 19))
    in
    if p7 then
        if (96 == ({ a = 79, b = "s47" }).a) then
            case Nothing of
                Just x10 ->
                    37

                Nothing ->
                    ((57 + 68) + (26 + 41))

        else
            (String.length ({ a = 15, b = "s55" }).b)

    else
        86


v13 : U -> R -> String
v13 p11 p12 =
    let
        l14 =
            let
                l15 =
                    (List.map (\e16 -> e16) [])
            in
            ({ p12 | a = 66 }).b
    in
    ({ a = 68, b = "s76" }).b


v18 p17 =
    (String.fromInt 30)
