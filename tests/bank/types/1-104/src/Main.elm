-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v12 : t0 -> t1 -> { a : number2, b : elm/core:String.String }
-- expect-type: v15 : elm/core:List.List elm/core:Basics.Int -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v17 : app:Main.U -> app:Main.U
-- expect-type: v4 : t0 -> app:Main.U
-- expect-type: v5 : app:Main.U
-- expect-type: v9 : elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,elm/core:Basics.eq(_,_))
-- expect-resolved: v12 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v15 = elm/core:Maybe.Just ;
-- expect-resolved: v17 = app:Main.B,app:Main.C,app:Main.v4,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v4 = app:Main.A ;
-- expect-resolved: v5 = app:Main.A,app:Main.C,app:Main.v4,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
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


v1 =
    case (Just "s98") of
        Just x2 ->
            False

        Nothing ->
            ((not False) && (71 == 41))


v4 p3 =
    (A 78)


v5 : U
v5 =
    case (Just ("s17" ++ "s73")) of
        Just x6 ->
            (A 47)

        Nothing ->
            case (v4 ({ a = 73, b = "s72" }).b) of
                A n7 ->
                    C

                B s8 ->
                    (v4 (s8 ++ "s13"))

                C ->
                    C


v9 =
    False


v12 p10 p11 =
    { a = 37, b = ("s92" ++ "s10") }


v15 : List Int -> String -> Maybe String
v15 p13 p14 =
    (Just ({ a = 75, b = "s95" }).b)


v17 p16 =
    case C of
        A n18 ->
            (v4 (String.fromInt n18))

        B s19 ->
            let
                l20 =
                    (B (s19 ++ s19))
            in
            (v4 ("s71" ++ "s38"))

        C ->
            p16
