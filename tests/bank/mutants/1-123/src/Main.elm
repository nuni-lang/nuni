-- expect: accept
-- expect-type: v1 : app:Main.U
-- expect-type: v13 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v15 : app:Main.U -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Int
-- expect-type: v5 : comparable0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v1 = app:Main.B,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = app:Main.v2,app:Main.v5,elm/core:Basics.not,elm/core:Maybe.Just ;
-- expect-resolved: v2 = elm/core:String.fromInt,elm/core:String.length ;
-- expect-resolved: v5 = app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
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
    (B ("s32" ++ "s99"))


v2 =
    (String.length (String.fromInt 75))


v5 p3 p4 =
    case C of
        A n6 ->
            case (B ("s97" ++ "s34")) of
                A n8 ->
                    False

                B s9 ->
                    False

                C ->
                    False

        B s7 ->
            case (Just s7) of
                Just x10 ->
                    (p3 < p3)

                Nothing ->
                    False

        C ->
            (not (not True))


v13 : String -> Maybe String -> Maybe String
v13 p11 p12 =
    p12


v15 : U -> Maybe String
v15 p14 =
    if (not (v5 v2 7)) then
        (Just ({ a = 63, b = "s32" }).b)

    else
        (Just ({ a = 6, b = "s5" }).b)
