-- expect: accept
-- expect-type: v11 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Basics.Bool
-- expect-type: v13 : elm/core:String.String
-- expect-type: v17 : { a : number0, b : elm/core:String.String }
-- expect-type: v2 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v20 : elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v11 = elm/core:Basics.and,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.lt(_,_)
-- expect-resolved: v13 = app:Main.v11,elm/core:Basics.lt,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v17 = app:Main.v13,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.A,elm/core:Basics.add,elm/core:Basics.not,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v20 = elm/core:Maybe.Nothing ;
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.eq(_,_)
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
    case (A 68) of
        A n3 ->
            if (not (not True)) then
                { a = (String.length "s79"), b = (String.fromInt n3) }

            else
                { a = 79, b = (String.fromInt 95) }

        B s4 ->
            case (A 20) of
                A n5 ->
                    { a = (List.length []), b = "s29" }

                B s6 ->
                    { a = (List.length []), b = s4 }

                C ->
                    { a = ({ a = 83, b = "s8" }).a, b = "s72" }

        C ->
            { a = (34 + 8), b = ({ a = 49, b = "s8" }).b }


v8 p7 =
    if ((String.length p7) == ({ a = 18, b = "s53" }).a) then
        [ (2 + 67), ({ a = 35, b = p7 }).a ]

    else
        [ (List.length []), (List.length []) ]


v11 p9 p10 =
    case (Just "s6") of
        Just x12 ->
            if ((False && p10) && p10) then
                (p9 < (String.length "s24"))

            else
                p10

        Nothing ->
            p10


v13 : String
v13 =
    if (not (45 < 28)) then
        case (Just (String.fromInt 60)) of
            Just x14 ->
                ({ a = 82, b = x14 }).b

            Nothing ->
                (String.fromInt (List.length []))

    else
        let
            l15 =
                (v11 56 (86 < 60))
        in
        let
            l16 =
                True
        in
        ({ a = 45, b = "s82" }).b


v17 =
    { a = ({ a = 31, b = v13 }).a, b = ("s89" ++ "s32") }


v20 : Int -> Bool -> Maybe String
v20 p18 p19 =
    Nothing
