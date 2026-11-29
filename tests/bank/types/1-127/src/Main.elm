-- expect: accept
-- expect-type: v13 : app:Main.U
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v20 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v23 : t0 -> { t1 | a : elm/core:Basics.Int } -> elm/core:Basics.Bool
-- expect-type: v3 : elm/core:Basics.Bool -> app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v13 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v19 = app:Main.v13 ;
-- expect-resolved: v20 = ;
-- expect-resolved: v23 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.eq(elm/core:Basics.add(_,_),elm/core:Basics.add(_,_)) elm/core:Basics.lt(_,_)
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> U -> Maybe String
v3 p1 p2 =
    let
        l4 =
            let
                l5 =
                    { a = (String.length "s54"), b = ({ a = 31, b = "s73" }).b }
            in
            let
                l6 =
                    57
            in
            case (A l6) of
                A n7 ->
                    l6

                B s8 ->
                    l6

                C ->
                    l6
    in
    case (Just ("s72" ++ "s28")) of
        Just x9 ->
            case p2 of
                A n10 ->
                    (Just "s58")

                B s11 ->
                    Nothing

                C ->
                    Nothing

        Nothing ->
            case (Just ("s0" ++ "s31")) of
                Just x12 ->
                    (Just ({ a = l4, b = x12 }).b)

                Nothing ->
                    (Just ({ a = 36, b = "s1" }).b)


v13 : U
v13 =
    case (A (24 + 35)) of
        A n14 ->
            case (A ({ a = 11, b = "s70" }).a) of
                A n16 ->
                    (B (String.fromInt 5))

                B s17 ->
                    C

                C ->
                    (B "s19")

        B s15 ->
            (A (List.length []))

        C ->
            (B ("s81" ++ "s58"))


v19 : Maybe String -> U
v19 p18 =
    v13


v20 : List Int
v20 =
    []


v23 p21 p22 =
    let
        l24 =
            case (B (String.fromInt 61)) of
                A n25 ->
                    True

                B s26 ->
                    ((79 + 53) == (41 + 36))

                C ->
                    True
    in
    ((p22).a < (List.length []))
