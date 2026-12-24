-- expect: accept
-- expect-type: v14 : t0 -> t1 -> number2
-- expect-type: v16 : t0 -> elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v14 = ;
-- expect-resolved: v16 = ;
-- expect-resolved: v2 = app:Main.C,elm/core:List.map,elm/core:Maybe.Nothing ;
-- expect-resolved: v8 = elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.eq(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> List Int
v2 p1 =
    let
        l3 =
            C
    in
    let
        l4 =
            case Nothing of
                Just x5 ->
                    (List.map (\e6 -> p1) (List.map (\e7 -> 2) []))

                Nothing ->
                    [ p1, ({ a = p1, b = "s46" }).a ]
    in
    []


v8 : Maybe String
v8 =
    case (Just "s14") of
        Just x9 ->
            let
                l10 =
                    (not (49 == 89))
            in
            (Just "s86")

        Nothing ->
            case (Just "s74") of
                Just x11 ->
                    Nothing

                Nothing ->
                    (Just "s19")


v14 p12 p13 =
    80


v16 p15 =
    ({ a = 48, b = "s56" }).b
