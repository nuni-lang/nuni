-- expect: accept
-- expect-type: v11 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v18 : app:Main.U
-- expect-type: v3 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v9 : t0 -> elm/core:String.String
-- expect-resolved: v11 = app:Main.A,app:Main.C,app:Main.v3,app:Main.v9,elm/core:Basics.append,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v18 = app:Main.A ;
-- expect-resolved: v3 = app:Main.B,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
-- expect-resolved: v9 = elm/core:String.fromInt ;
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
    case C of
        A n4 ->
            Nothing

        B s5 ->
            case (B "s92") of
                A n6 ->
                    (Just ({ a = 73, b = s5 }).b)

                B s7 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v9 p8 =
    (String.fromInt 87)


v11 p10 =
    case C of
        A n12 ->
            case (A 84) of
                A n14 ->
                    (v3 [ 16, 37 ] (String.fromInt n12))

                B s15 ->
                    Nothing

                C ->
                    Nothing

        B s13 ->
            case C of
                A n16 ->
                    (Just (v9 s13))

                B s17 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s13))

        C ->
            (v3 (64 :: []) "s83")


v18 : U
v18 =
    (A 38)
