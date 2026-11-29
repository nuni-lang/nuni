-- expect: accept
-- expect-type: v12 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v15 : t0 -> elm/core:Basics.Bool -> elm/core:Maybe.Maybe t0
-- expect-type: v3 : app:Main.U -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v5 : t0 -> elm/core:String.String
-- expect-type: v7 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v12 = app:Main.v9 ;
-- expect-resolved: v15 = app:Main.v12,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v3 = elm/core:Basics.eq ; elm/core:Basics.eq(_,_)
-- expect-resolved: v5 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = ;
-- expect-resolved: v9 = app:Main.C,app:Main.v3,app:Main.v7,elm/core:Basics.and,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.and(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> Int -> Bool
v3 p1 p2 =
    (91 == p2)


v5 p4 =
    ((String.fromInt 64) ++ "s35")


v7 : R -> Int
v7 p6 =
    59


v9 p8 =
    let
        l10 =
            let
                l11 =
                    [ (List.length []), (List.length []) ]
            in
            if ((not True) && (v3 C 80)) then
                16

            else
                (v7 p8)
    in
    (Just ({ p8 | a = 55 }).b)


v12 : Maybe String
v12 =
    (v9 { a = 7, b = "s18" })


v15 p13 p14 =
    case v12 of
        Just x16 ->
            if (p14 && (44 == 87)) then
                (Just p13)

            else
                Nothing

        Nothing ->
            (Just p13)
