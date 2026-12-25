-- expect: accept
-- expect-type: v10 : elm/core:Basics.Bool
-- expect-type: v12 : elm/core:String.String
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v20 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v24 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v10 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.lt(_,_)
-- expect-resolved: v12 = app:Main.A,app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.B,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v20 = elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v24 = app:Main.B,app:Main.v10,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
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
    let
        l3 =
            (List.length (6 :: []))
    in
    case (B "s19") of
        A n4 ->
            p1

        B s5 ->
            case (Just ({ a = l3, b = s5 }).b) of
                Just x6 ->
                    [ (String.length "s21"), 97 ]

                Nothing ->
                    []

        C ->
            case (B ({ a = 73, b = "s70" }).b) of
                A n7 ->
                    ((String.length "s38") :: (List.map (\e9 -> 48) []))

                B s8 ->
                    [ l3, l3 ]

                C ->
                    p1


v10 : Bool
v10 =
    case Nothing of
        Just x11 ->
            (86 < 36)

        Nothing ->
            ((25 == 27) && (not True))


v12 =
    if (False && True) then
        case (Just ("s96" ++ "s78")) of
            Just x13 ->
                ({ a = 14, b = x13 }).b

            Nothing ->
                "s37"

    else
        if True then
            case (A 26) of
                A n14 ->
                    "s32"

                B s15 ->
                    ({ a = 90, b = "s13" }).b

                C ->
                    ({ a = 86, b = "s90" }).b

        else
            case C of
                A n16 ->
                    ({ a = n16, b = "s58" }).b

                B s17 ->
                    ("s72" ++ (String.fromInt 95))

                C ->
                    (String.fromInt (List.length []))


v20 : List Int -> List Int -> List Int
v20 p18 p19 =
    ((78 + 18) :: (List.map (\e21 -> 73) p18))


v24 : Maybe String -> List Int -> Maybe String
v24 p22 p23 =
    if v10 then
        case p22 of
            Just x25 ->
                (Just "s93")

            Nothing ->
                p22

    else
        case (B (String.fromInt 73)) of
            A n26 ->
                (Just "s20")

            B s27 ->
                (Just s27)

            C ->
                Nothing
