-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v12 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-type: v16 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int
-- expect-type: v9 : elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v12 = app:Main.B,app:Main.v3,elm/core:Basics.add,elm/core:Basics.eq,elm/core:String.fromInt ; elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v16 = elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.B,app:Main.v1,elm/core:Basics.add,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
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


v1 : String
v1 =
    case Nothing of
        Just x2 ->
            if (96 < (List.length [])) then
                "s58"

            else
                x2

        Nothing ->
            (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v3 : Int
v3 =
    let
        l4 =
            (B v1)
    in
    case (B "s35") of
        A n5 ->
            case (B (String.fromInt 70)) of
                A n7 ->
                    (String.length (String.fromInt n5))

                B s8 ->
                    n5

                C ->
                    48

        B s6 ->
            (({ a = 63, b = s6 }).a + 47)

        C ->
            ((List.length []) + 21)


v9 : List Int
v9 =
    []


v12 p10 p11 =
    let
        l13 =
            case (B (String.fromInt 61)) of
                A n14 ->
                    True

                B s15 ->
                    (v3 == (36 + v3))

                C ->
                    False
    in
    False


v16 : Maybe String
v16 =
    (Just ("s74" ++ "s86"))
