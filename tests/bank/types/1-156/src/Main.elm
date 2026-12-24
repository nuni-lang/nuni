-- expect: accept
-- expect-type: v13 : t0 -> elm/core:String.String
-- expect-type: v15 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v22 : app:Main.U
-- expect-type: v3 : t0 -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v7 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v13 = elm/core:String.fromInt ;
-- expect-resolved: v15 = app:Main.A,app:Main.C,app:Main.v13,app:Main.v7,elm/core:Basics.append,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v22 = app:Main.A ;
-- expect-resolved: v3 = elm/core:String.length ;
-- expect-resolved: v7 = app:Main.B,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    case p2 of
        Just x4 ->
            (String.length x4)

        Nothing ->
            51


v7 p5 p6 =
    case C of
        A n8 ->
            Nothing

        B s9 ->
            case (B "s92") of
                A n10 ->
                    (Just ({ a = 73, b = s9 }).b)

                B s11 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v13 p12 =
    (String.fromInt 87)


v15 p14 =
    case C of
        A n16 ->
            case (A 84) of
                A n18 ->
                    (v7 [ 16, 37 ] (String.fromInt n16))

                B s19 ->
                    Nothing

                C ->
                    Nothing

        B s17 ->
            case C of
                A n20 ->
                    (Just (v13 s17))

                B s21 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s17))

        C ->
            (v7 (64 :: []) "s83")


v22 : U
v22 =
    (A 38)
