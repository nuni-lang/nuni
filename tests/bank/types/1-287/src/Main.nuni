-- expect: accept
-- expect-type: v13 : elm/core:String.String -> t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v17 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v18 : elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v5 : t0 -> t1 -> { a : elm/core:Basics.Int, b : t0 }
-- expect-type: v8 : elm/core:String.String -> elm/core:String.String
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v13 = app:Main.v8,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v17 = elm/core:Basics.add,elm/core:Basics.lt,elm/core:Basics.not ; elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v18 = ;
-- expect-resolved: v2 = elm/core:List.length,elm/core:String.length ;
-- expect-resolved: v5 = app:Main.v2,elm/core:List.length ;
-- expect-resolved: v8 = ;
-- expect-resolved: v9 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:List.map ; elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> List Int
v2 p1 =
    [ (List.length []), (String.length "s86") ]


v5 p3 p4 =
    let
        l6 =
            (List.length (v2 False))
    in
    { a = ({ a = l6, b = "s48" }).a, b = ({ a = 64, b = p3 }).b }


v8 : String -> String
v8 p7 =
    p7


v9 : List Int
v9 =
    if (68 == (26 + 41)) then
        (List.map (\e10 -> ({ a = 55, b = "s11" }).a) [])

    else
        [ (List.length []), 18 ]


v13 p11 p12 =
    case (Just "s0") of
        Just x14 ->
            (Just ("s47" ++ "s21"))

        Nothing ->
            if False then
                (Just (v8 p11))

            else
                (Just (String.fromInt 13))


v17 p15 p16 =
    if False then
        if True then
            False

        else
            (not (55 < 90))

    else
        (82 < (73 + 47))


v18 : String
v18 =
    ({ a = 53, b = "s6" }).b
