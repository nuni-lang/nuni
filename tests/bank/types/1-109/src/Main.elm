-- expect: accept
-- expect-type: v1 : { a : number0, b : elm/core:String.String }
-- expect-type: v10 : t0 -> t1 -> t0
-- expect-type: v13 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v15 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v21 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-type: v25 : elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:String.fromInt ;
-- expect-resolved: v10 = elm/core:Basics.not ;
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = app:Main.B,app:Main.C,app:Main.v1,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v2 = app:Main.A,elm/core:Basics.add,elm/core:Basics.and,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_) elm/core:Basics.and(_,_) elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v21 = app:Main.v1,elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v25 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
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
    { a = 18, b = (String.fromInt 94) }


v2 : List Int
v2 =
    case (A (37 + 5)) of
        A n3 ->
            case Nothing of
                Just x5 ->
                    []

                Nothing ->
                    (78 :: (List.map (\e6 -> 89) []))

        B s4 ->
            let
                l7 =
                    (False && False)
            in
            (({ a = 97, b = "s44" }).a :: [])

        C ->
            [ (List.length []), (List.length []) ]


v10 p8 p9 =
    if (not True) then
        p8

    else
        p8


v13 : String -> Maybe String -> Maybe String
v13 p11 p12 =
    p12


v15 : U -> Maybe String
v15 p14 =
    if (not True) then
        case (B "s24") of
            A n16 ->
                Nothing

            B s17 ->
                (Just ({ v1 | a = 70 }).b)

            C ->
                (Just (String.fromInt 6))

    else
        case C of
            A n18 ->
                Nothing

            B s19 ->
                Nothing

            C ->
                Nothing


v21 p20 =
    case (Just (v1).b) of
        Just x22 ->
            case (Just x22) of
                Just x23 ->
                    v1

                Nothing ->
                    v1

        Nothing ->
            { a = ({ v1 | a = 70 }).a, b = (String.fromInt 81) }


v25 : Bool -> List Int
v25 p24 =
    case (Just ("s79" ++ "s53")) of
        Just x26 ->
            []

        Nothing ->
            []
