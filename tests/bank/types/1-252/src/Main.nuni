-- expect: accept
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v2 : elm/core:String.String -> elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-type: v9 : elm/core:String.String
-- expect-resolved: v11 = app:Main.v9,elm/core:List.map,elm/core:String.length ;
-- expect-resolved: v2 = app:Main.B,elm/core:Basics.and,elm/core:Basics.append,elm/core:Basics.lt,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.lt(_,_),elm/core:Basics.lt(_,_)) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(elm/core:Basics.append(_,_),_)
-- expect-resolved: v7 = elm/core:Basics.and,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.lt(_,_)
-- expect-resolved: v9 = app:Main.v2,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,elm/core:Basics.append(_,_)) elm/core:Basics.lt(_,_)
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
    if True then
        if ((66 < 25) && (33 < 22)) then
            if False then
                (String.fromInt 83)

            else
                p1

        else
            ((p1 ++ "s49") ++ (String.fromInt 7))

    else
        case (B (String.fromInt 40)) of
            A n3 ->
                (({ a = n3, b = p1 }).b ++ "s67")

            B s4 ->
                (p1 ++ p1)

            C ->
                "s34"


v7 p5 p6 =
    case (Just "s6") of
        Just x8 ->
            if ((False && p6) && p6) then
                (p5 < (String.length "s24"))

            else
                p6

        Nothing ->
            p6


v9 : String
v9 =
    if (not (45 < 28)) then
        case (Just ("s31" ++ "s26")) of
            Just x10 ->
                ("s16" ++ (x10 ++ x10))

            Nothing ->
                "s56"

    else
        (({ a = 93, b = "s48" }).b ++ (v2 "s14"))


v11 : List Int
v11 =
    if False then
        (List.map (\e12 -> ({ a = e12, b = "s56" }).a) [])

    else
        (List.map (\e13 -> (String.length v9)) [ 78, 98 ])
