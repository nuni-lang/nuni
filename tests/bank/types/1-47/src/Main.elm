-- expect: accept
-- expect-type: v12 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v13 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : elm/core:String.String -> app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v4 : { a : number0, b : elm/core:String.String }
-- expect-type: v6 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-type: v9 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-resolved: v12 = app:Main.v7 ;
-- expect-resolved: v13 = app:Main.C,app:Main.v4,app:Main.v6,elm/core:List.length,elm/core:List.map,elm/core:String.length ;
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v6 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_)
-- expect-resolved: v7 = elm/core:Basics.eq,elm/core:String.length ; elm/core:Basics.eq(_,_)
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


v3 : String -> U -> R
v3 p1 p2 =
    { a = ({ a = 46, b = "s4" }).a, b = p1 }


v4 =
    case (Just ("s74" ++ "s28")) of
        Just x5 ->
            if False then
                { a = 9, b = ("s1" ++ "s75") }

            else
                { a = ({ a = 63, b = "s56" }).a, b = x5 }

        Nothing ->
            { a = 40, b = "s96" }


v6 =
    if ((56 == 15) && True) then
        (Just (String.fromInt 94))

    else
        Nothing


v7 : Bool
v7 =
    ((String.length "s14") == 32)


v9 p8 =
    { a = ({ a = 78, b = "s81" }).a, b = "s61" }


v12 p10 p11 =
    v7


v13 : List Int
v13 =
    case C of
        A n14 ->
            let
                l16 =
                    ({ a = n14, b = "s90" }).a
            in
            [ n14, (List.length []) ]

        B s15 ->
            (List.map (\e17 -> (List.length [])) [])

        C ->
            case v6 of
                Just x18 ->
                    (List.map (\e19 -> (String.length "s18")) [ 17, 54 ])

                Nothing ->
                    [ ({ v4 | a = 41 }).a, ({ a = 70, b = "s94" }).a ]
