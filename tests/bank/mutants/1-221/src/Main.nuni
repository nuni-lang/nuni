-- expect: accept
-- expect-type: v10 : t0 -> t1 -> { a : elm/core:Basics.Int }
-- expect-type: v13 : t0 -> elm/core:String.String
-- expect-type: v14 : elm/core:String.String
-- expect-type: v2 : t0 -> { a : elm/core:Basics.Int }
-- expect-type: v3 : elm/core:Basics.Bool
-- expect-type: v5 : t0 -> elm/core:String.String
-- expect-resolved: v10 = app:Main.B,app:Main.v2 ;
-- expect-resolved: v13 = ;
-- expect-resolved: v14 = app:Main.B,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v3 = elm/core:Basics.lt,elm/core:Basics.not ; elm/core:Basics.lt(_,_)
-- expect-resolved: v5 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    { a = (String.length "s30") }


v3 =
    if True then
        False

    else
        (not (55 < 90))


v5 p4 =
    case (Just ("s47" ++ "s93")) of
        Just x6 ->
            case (Just "s87") of
                Just x7 ->
                    x7

                Nothing ->
                    "s50"

        Nothing ->
            "s35"


v10 p8 p9 =
    let
        l11 =
            5
    in
    (v2 (B "s18"))


v13 p12 =
    "s38"


v14 : String
v14 =
    case Nothing of
        Just x15 ->
            x15

        Nothing ->
            case (B (String.fromInt 82)) of
                A n16 ->
                    ({ a = 29, b = "s20" }).b

                B s17 ->
                    ({ a = 37, b = "s27" }).b

                C ->
                    "s44"
