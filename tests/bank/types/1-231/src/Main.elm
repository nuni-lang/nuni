-- expect: accept
-- expect-type: v1 : elm/core:Basics.Int
-- expect-type: v10 : elm/core:String.String -> t0 -> { a : number1, b : elm/core:String.String }
-- expect-type: v15 : elm/core:Basics.Bool -> elm/core:String.String -> elm/core:String.String
-- expect-type: v21 : t0 -> t1 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : elm/core:Basics.Bool
-- expect-type: v6 : app:Main.U
-- expect-type: v7 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = app:Main.C,elm/core:Maybe.Just,elm/core:String.length ;
-- expect-resolved: v10 = app:Main.v1,elm/core:Basics.append,elm/core:Basics.eq,elm/core:List.length,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_)
-- expect-resolved: v15 = elm/core:Basics.append,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v21 = app:Main.A,app:Main.v1,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_)
-- expect-resolved: v5 = app:Main.v1,elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v6 = app:Main.A ;
-- expect-resolved: v7 = app:Main.v1,elm/core:Maybe.Just,elm/core:String.fromInt ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x2 ->
            case C of
                A n3 ->
                    ({ a = 46, b = x2 }).a

                B s4 ->
                    (String.length s4)

                C ->
                    (String.length ({ a = 39, b = "s73" }).b)

        Nothing ->
            ({ a = 44, b = "s80" }).a


v5 : Bool
v5 =
    (53 < v1)


v6 : U
v6 =
    (A 91)


v7 : Maybe String
v7 =
    (Just (String.fromInt v1))


v10 p8 p9 =
    let
        l11 =
            (List.length [])
    in
    let
        l12 =
            (Just ("s7" ++ p8))
    in
    if (v1 == (List.length [])) then
        { a = 41, b = "s48" }

    else
        { a = 14, b = "s41" }


v15 : Bool -> String -> String
v15 p13 p14 =
    case (Just (p14 ++ "s40")) of
        Just x16 ->
            p14

        Nothing ->
            let
                l17 =
                    (List.map (\e18 -> e18) [])
            in
            ({ a = 30, b = "s47" }).b


v21 p19 p20 =
    case (A 18) of
        A n22 ->
            case (A (String.length "s30")) of
                A n24 ->
                    (List.map (\e26 -> 48) [])

                B s25 ->
                    []

                C ->
                    []

        B s23 ->
            (99 :: [ 93, v1 ])

        C ->
            (List.map (\e27 -> 40) [ 93, v1 ])
