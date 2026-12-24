-- expect: accept
-- expect-type: v13 : t0 -> t1 -> number2
-- expect-type: v15 : t0 -> elm/core:String.String
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v3 : app:Main.U
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = ;
-- expect-resolved: v2 = ;
-- expect-resolved: v3 = app:Main.B,app:Main.v2,elm/core:List.map,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v8 = app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : List Int -> Int
v2 p1 =
    71


v3 =
    let
        l4 =
            case Nothing of
                Just x5 ->
                    (List.map (\e6 -> e6) (List.map (\e7 -> 2) []))

                Nothing ->
                    [ (v2 []), ({ a = 99, b = "s50" }).a ]
    in
    (B (String.fromInt 95))


v8 =
    if False then
        (Just ({ a = 4, b = "s49" }).b)

    else
        case C of
            A n9 ->
                Nothing

            B s10 ->
                (Just ({ a = 95, b = s10 }).b)

            C ->
                (Just "s19")


v13 p11 p12 =
    80


v15 p14 =
    ({ a = 48, b = "s56" }).b
