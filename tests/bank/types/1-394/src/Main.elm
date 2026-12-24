-- expect: accept
-- expect-type: v16 : t0 -> elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : elm/core:String.String
-- expect-type: v7 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v16 = app:Main.v7,app:Main.v9,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = elm/core:String.length ;
-- expect-resolved: v4 = ;
-- expect-resolved: v7 = elm/core:Basics.add,elm/core:Basics.lt,elm/core:Basics.not ; elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v9 = app:Main.B,app:Main.C,app:Main.v4,app:Main.v7,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> R
v2 p1 =
    let
        l3 =
            False
    in
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v4 : String
v4 =
    "s45"


v7 p5 p6 =
    if (({ a = 39, b = "s51" }).a < (77 + 89)) then
        let
            l8 =
                [ 64, 78 ]
        in
        (not (31 < 65))

    else
        False


v9 =
    case C of
        A n10 ->
            if (v7 (B "s56") []) then
                ((String.length v4) :: [])

            else
                (List.map (\e12 -> n10) [])

        B s11 ->
            [ ({ a = 21, b = "s89" }).a, 14 ]

        C ->
            (List.map (\e13 -> ({ a = 8, b = v4 }).a) [ 20, 8 ])


v16 p14 p15 =
    let
        l17 =
            if (v7 p14 v9) then
                { a = (String.length "s55"), b = "s1" }

            else
                { a = 44, b = ("s6" ++ p15) }
    in
    case (Just (String.fromInt 62)) of
        Just x18 ->
            v9

        Nothing ->
            []
