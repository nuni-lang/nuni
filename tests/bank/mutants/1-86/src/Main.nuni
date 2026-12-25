-- expect: accept
-- expect-type: v13 : t0 -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v17 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v22 : app:Main.U
-- expect-type: v3 : t0 -> elm/core:Basics.Int -> elm/core:String.String
-- expect-type: v5 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : app:Main.U -> elm/core:Basics.Bool
-- expect-type: v9 : app:Main.U
-- expect-resolved: v13 = elm/core:String.length ;
-- expect-resolved: v17 = app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v22 = app:Main.B,app:Main.v3,app:Main.v7,app:Main.v9,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:String.fromInt ;
-- expect-resolved: v5 = elm/core:Maybe.Nothing ;
-- expect-resolved: v7 = app:Main.v5,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.length ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_)) elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v9 = app:Main.A,app:Main.B,app:Main.v3,elm/core:Maybe.Just,elm/core:String.length ;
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
    (String.fromInt p2)


v5 : U -> Maybe String
v5 p4 =
    Nothing


v7 p6 =
    case (v5 p6) of
        Just x8 ->
            ((not False) && (71 == 41))

        Nothing ->
            ((List.length []) == (37 + 78))


v9 : U
v9 =
    case (Just "s17") of
        Just x10 ->
            (B (v3 65 14))

        Nothing ->
            (A (String.length "s72"))


v13 p11 p12 =
    case p12 of
        Just x14 ->
            (String.length x14)

        Nothing ->
            51


v17 p15 p16 =
    case C of
        A n18 ->
            case (Just p16) of
                Just x20 ->
                    (Just (String.fromInt 86))

                Nothing ->
                    Nothing

        B s19 ->
            (Just ({ a = 9, b = "s57" }).b)

        C ->
            let
                l21 =
                    60
            in
            (Just "s49")


v22 =
    let
        l23 =
            (B ("s16" ++ "s68"))
    in
    if (v7 v9) then
        l23

    else
        let
            l24 =
                { b = "s53" }
        in
        (B (v3 20 28))
