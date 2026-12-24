-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v11 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v13 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v19 : app:Main.U
-- expect-type: v20 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v24 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-type: v3 : elm/core:String.String
-- expect-resolved: v1 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Nothing ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:Basics.lt(_,_)
-- expect-resolved: v11 = elm/core:Basics.add,elm/core:List.cons ; elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v13 = app:Main.B,app:Main.C,app:Main.v3,elm/core:Maybe.Just ;
-- expect-resolved: v19 = app:Main.C ;
-- expect-resolved: v20 = app:Main.v11,elm/core:List.map ;
-- expect-resolved: v24 = elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.A,app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    case Nothing of
        Just x2 ->
            (86 < 36)

        Nothing ->
            ((25 == 27) && (not True))


v3 =
    if (False && True) then
        case (Just ("s96" ++ "s78")) of
            Just x4 ->
                ({ a = 14, b = x4 }).b

            Nothing ->
                "s37"

    else
        if True then
            case (A 26) of
                A n5 ->
                    "s32"

                B s6 ->
                    ({ a = 90, b = "s13" }).b

                C ->
                    ({ a = 86, b = "s90" }).b

        else
            case C of
                A n7 ->
                    ({ a = n7, b = "s58" }).b

                B s8 ->
                    ("s72" ++ (String.fromInt 95))

                C ->
                    (String.fromInt (List.length []))


v11 : List Int -> List Int -> List Int
v11 p9 p10 =
    ((92 + 78) :: [])


v13 : R -> U
v13 p12 =
    case C of
        A n14 ->
            case (Just v3) of
                Just x16 ->
                    C

                Nothing ->
                    C

        B s15 ->
            let
                l17 =
                    C
            in
            case (Just "s99") of
                Just x18 ->
                    l17

                Nothing ->
                    l17

        C ->
            (B "s40")


v19 =
    C


v20 =
    (v11 [] (List.map (\e21 -> e21) []))


v24 p22 p23 =
    let
        l25 =
            5
    in
    { a = 77, b = (String.fromInt 15) }
