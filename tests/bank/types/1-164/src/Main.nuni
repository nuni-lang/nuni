-- expect: accept
-- expect-type: v12 : t0 -> elm/core:String.String
-- expect-type: v14 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v21 : app:Main.U
-- expect-type: v3 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v6 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v12 = elm/core:String.fromInt ;
-- expect-resolved: v14 = app:Main.A,app:Main.C,app:Main.v12,app:Main.v6,elm/core:Basics.append,elm/core:List.cons,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v21 = app:Main.A ;
-- expect-resolved: v3 = elm/core:Basics.not ;
-- expect-resolved: v6 = app:Main.B,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Int -> Bool
v3 p1 p2 =
    (not False)


v6 p4 p5 =
    case C of
        A n7 ->
            Nothing

        B s8 ->
            case (B "s92") of
                A n9 ->
                    (Just ({ a = 73, b = s8 }).b)

                B s10 ->
                    (Just ({ a = 75, b = "s95" }).b)

                C ->
                    Nothing

        C ->
            (Just "s61")


v12 p11 =
    (String.fromInt 87)


v14 p13 =
    case C of
        A n15 ->
            case (A 84) of
                A n17 ->
                    (v6 [ 16, 37 ] (String.fromInt n15))

                B s18 ->
                    Nothing

                C ->
                    Nothing

        B s16 ->
            case C of
                A n19 ->
                    (Just (v12 s16))

                B s20 ->
                    Nothing

                C ->
                    (Just ("s29" ++ s16))

        C ->
            (v6 (64 :: []) "s83")


v21 : U
v21 =
    (A 38)
