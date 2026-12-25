-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v2 : elm/core:String.String
-- expect-type: v6 : elm/core:Basics.Int
-- expect-resolved: v1 = ;
-- expect-resolved: v2 = app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v6 = app:Main.B,app:Main.v2,elm/core:Basics.add,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    True


v2 =
    case (Just ("s72" ++ "s28")) of
        Just x3 ->
            case C of
                A n4 ->
                    "s90"

                B s5 ->
                    "s58"

                C ->
                    x3

        Nothing ->
            (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v6 : Int
v6 =
    let
        l7 =
            (B v2)
    in
    case (B "s35") of
        A n8 ->
            case (B (String.fromInt 70)) of
                A n10 ->
                    (String.length (String.fromInt n8))

                B s11 ->
                    n8

                C ->
                    48

        B s9 ->
            (({ a = 63, b = s9 }).a + 47)

        C ->
            ((List.length []) + 21)
