-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v10 : t0 -> elm/core:String.String
-- expect-type: v12 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v19 : app:Main.U
-- expect-type: v4 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v1 = ;
-- expect-resolved: v10 = elm/core:String.fromInt ;
-- expect-resolved: v12 = app:Main.A,app:Main.C,app:Main.v10,app:Main.v4,elm/core:Basics.append,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v19 = app:Main.A ;
-- expect-resolved: v4 = app:Main.B,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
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
    False


v4 p2 p3 =
    case C of
        A n5 ->
            Nothing

        B s6 ->
            case (B "s92") of
                A n7 ->
                    (Just ({ a = 73, b = s6 }).b)

                B s8 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v10 p9 =
    (String.fromInt 87)


v12 p11 =
    case C of
        A n13 ->
            case (A 84) of
                A n15 ->
                    (v4 [ 16, 37 ] (String.fromInt n13))

                B s16 ->
                    Nothing

                C ->
                    Nothing

        B s14 ->
            case C of
                A n17 ->
                    (Just (v10 s14))

                B s18 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s14))

        C ->
            (v4 (64 :: []) "s83")


v19 : U
v19 =
    (A 38)
