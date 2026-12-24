-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v12 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v13 : elm/core:Basics.Int
-- expect-type: v19 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v25 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v27 : t0 -> elm/core:String.String
-- expect-type: v28 : elm/core:String.String
-- expect-resolved: v1 = app:Main.A,app:Main.C,elm/core:Basics.add,elm/core:Basics.and,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_) elm/core:Basics.and(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v12 = elm/core:Maybe.Just ;
-- expect-resolved: v13 = app:Main.B,app:Main.v12,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ;
-- expect-resolved: v19 = app:Main.B,elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:List.cons(_,_)
-- expect-resolved: v25 = app:Main.v13 ;
-- expect-resolved: v27 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v28 = app:Main.v13,app:Main.v27,elm/core:Basics.and,elm/core:Basics.not ; elm/core:Basics.and(_,elm/core:Basics.and(_,_)) elm/core:Basics.and(elm/core:Basics.and(_,_),_)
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
    case (A (37 + 5)) of
        A n2 ->
            case Nothing of
                Just x4 ->
                    []

                Nothing ->
                    (78 :: (List.map (\e5 -> 89) []))

        B s3 ->
            let
                l6 =
                    (False && False)
            in
            (({ a = 70, b = s3 }).a :: [ 51, 74 ])

        C ->
            case C of
                A n7 ->
                    [ ({ a = 28, b = "s17" }).a, n7 ]

                B s8 ->
                    [ (List.length []), 30 ]

                C ->
                    ((List.length []) :: (List.map (\e9 -> 18) []))


v12 : R -> Maybe String -> Maybe String
v12 p10 p11 =
    (Just ({ a = 10, b = "s18" }).b)


v13 =
    case (v12 { a = 37, b = "s36" } (Just "s49")) of
        Just x14 ->
            let
                l15 =
                    (List.length (List.map (\e16 -> 6) []))
            in
            case (B x14) of
                A n17 ->
                    n17

                B s18 ->
                    ({ a = 6, b = "s58" }).a

                C ->
                    ({ a = 46, b = x14 }).a

        Nothing ->
            80


v19 =
    case (B ({ a = 73, b = "s70" }).b) of
        A n20 -> ((List.length []) :: (List.map (\e22 -> e22) []))

        B s21 ->
            []

        C ->
            []


v25 p23 p24 =
    v13


v27 p26 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)


v28 =
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v27 { a = v13, b = "s48" })

        else
            (v27 { a = v13, b = "s41" })

    else
        ({ a = 15, b = "s13" }).b
