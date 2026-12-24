-- expect: accept
-- expect-type: v14 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v17 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v23 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v28 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : app:Main.U
-- expect-resolved: v14 = ;
-- expect-resolved: v17 = app:Main.v14,app:Main.v2,app:Main.v8,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v2 = app:Main.A,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v23 = app:Main.A,app:Main.v2,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v28 = app:Main.C,app:Main.v14,app:Main.v2,app:Main.v23,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v8 = elm/core:String.length ;
-- expect-resolved: v9 = app:Main.A,app:Main.B,app:Main.C,app:Main.v2,elm/core:String.fromInt ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> Int
v2 p1 =
    case (Just ("s80" ++ "s53")) of
        Just x3 ->
            case (A p1) of
                A n4 ->
                    (19 + n4)

                B s5 ->
                    p1

                C ->
                    p1

        Nothing ->
            case (Just "s19") of
                Just x6 ->
                    (List.length [ 65, 93 ])

                Nothing ->
                    95


v8 : Bool -> List Int
v8 p7 =
    [ 79, (String.length "s53") ]


v9 : U
v9 =
    if True then
        let
            l10 =
                (String.fromInt (v2 53))
        in
        let
            l11 =
                (B l10)
        in
        (A 98)

    else
        C


v14 : Int -> Int -> Bool
v14 p12 p13 =
    True


v17 p15 p16 =
    if ((v2 22) == 24) then
        case (Just ("s17" ++ "s73")) of
            Just x18 ->
                (List.map (\e19 -> e19) [ 24, 82 ])

            Nothing ->
                (84 :: [])

    else
        let
            l20 =
                ("s79" ++ ({ a = 97, b = "s64" }).b)
        in
        (v8 (v14 72 27))


v23 : Maybe String -> R -> String
v23 p21 p22 =
    case (A (List.length [])) of
        A n24 ->
            case (Just (String.fromInt n24)) of
                Just x26 ->
                    ({ a = 9, b = "s57" }).b

                Nothing ->
                    "s53"

        B s25 ->
            (String.fromInt (v2 49))

        C ->
            "s87"


v28 p27 =
    case C of
        A n29 ->
            Nothing

        B s30 ->
            if (v14 60 (v2 16)) then
                (Just "s71")

            else
                (Just "s24")

        C ->
            let
                l31 =
                    Nothing
            in
            (Just (v23 l31 p27))
