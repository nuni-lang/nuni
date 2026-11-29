-- expect: accept
-- expect-type: v10 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : t0 -> app:Main.U
-- expect-type: v3 : app:Main.U
-- expect-type: v7 : elm/core:Basics.Bool
-- expect-resolved: v10 = app:Main.C,app:Main.v7,elm/core:Basics.and,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.and(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.A ;
-- expect-resolved: v3 = app:Main.A,app:Main.C,app:Main.v2,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v7 = ;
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
    (A 78)


v3 : U
v3 =
    case (Just ("s17" ++ "s73")) of
        Just x4 ->
            (A 47)

        Nothing ->
            case (v2 ({ a = 73, b = "s72" }).b) of
                A n5 ->
                    C

                B s6 ->
                    (v2 (s6 ++ "s13"))

                C ->
                    C


v7 =
    False


v10 p8 p9 =
    case C of
        A n11 ->
            case (Just ("s92" ++ "s10")) of
                Just x13 ->
                    (Just (String.fromInt n11))

                Nothing ->
                    (Just ({ a = 83, b = "s9" }).b)

        B s12 ->
            (Just "s61")

        C ->
            if (False && v7) then
                (Just (String.fromInt 85))

            else
                Nothing
