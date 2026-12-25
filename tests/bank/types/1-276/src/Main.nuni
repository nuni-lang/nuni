-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v11 : t0 -> app:Main.U
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v15 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v16 : elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool -> app:Main.U
-- expect-type: v9 : t0 -> elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.eq(_,_)
-- expect-resolved: v11 = app:Main.C ;
-- expect-resolved: v12 = app:Main.B,app:Main.v1 ;
-- expect-resolved: v15 = elm/core:Maybe.Just ;
-- expect-resolved: v16 = app:Main.v9,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v7 = app:Main.A,elm/core:List.length ;
-- expect-resolved: v9 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    if True then
        if (not (34 == 8)) then
            (List.map (\e2 -> (String.length "s7")) (List.map (\e3 -> 4) []))

        else
            case (Just "s18") of
                Just x4 ->
                    [ ({ a = 53, b = x4 }).a, 36 ]

                Nothing ->
                    []

    else
        case (Just (String.fromInt 35)) of
            Just x5 ->
                []

            Nothing ->
                []


v7 : Bool -> U
v7 p6 =
    (A (List.length []))


v9 p8 =
    True


v11 p10 =
    C


v12 : List Int
v12 =
    let
        l13 =
            (B ({ a = 17, b = "s38" }).b)
    in
    v1


v15 : U -> Maybe String
v15 p14 =
    (Just "s79")


v16 : String
v16 =
    if (not (45 < 28)) then
        case (Just ("s31" ++ "s26")) of
            Just x17 ->
                ({ a = 89, b = "s16" }).b

            Nothing ->
                (String.fromInt ({ a = 84, b = "s4" }).a)

    else
        if (v9 (String.length "s25")) then
            ({ a = 93, b = "s48" }).b

        else
            "s2"
