-- expect: accept
-- expect-type: v1 : elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v10 : { a : number0, b : elm/core:String.String }
-- expect-type: v11 : app:Main.U
-- expect-resolved: v1 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v10 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v11 = app:Main.B,elm/core:String.fromInt ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Maybe String
v1 =
    let
        l2 =
            case (B "s5") of
                A n3 ->
                    C

                B s4 ->
                    (B (String.fromInt 53))

                C ->
                    C
    in
    case C of
        A n5 ->
            case (A n5) of
                A n7 ->
                    Nothing

                B s8 ->
                    Nothing

                C ->
                    Nothing

        B s6 ->
            (Just ("s53" ++ "s55"))

        C ->
            case (Just "s59") of
                Just x9 ->
                    (Just "s30")

                Nothing ->
                    (Just "s98")


v10 =
    { a = 58, b = ("s32" ++ "s8") }


v11 : U
v11 =
    (B (String.fromInt 92))
