-- expect: accept
-- expect-type: v10 : { a : number0, b : elm/core:String.String }
-- expect-type: v11 : app:Main.U
-- expect-type: v12 : app:Main.U
-- expect-type: v16 : t0 -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v24 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v3 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String -> app:Main.U
-- expect-resolved: v10 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v11 = app:Main.A,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v12 = app:Main.A,app:Main.v11,app:Main.v3,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
-- expect-resolved: v16 = app:Main.C,app:Main.v12,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v24 = app:Main.v10 ;
-- expect-resolved: v3 = app:Main.A,app:Main.B,app:Main.C,elm/core:List.cons,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : R -> String -> U
v3 p1 p2 =
    case (Just "s20") of
        Just x4 ->
            let
                l5 =
                    [ (String.length "s93"), 5 ]
            in
            let
                l6 =
                    ((String.length x4) :: [])
            in
            case (B p2) of
                A n7 ->
                    (A n7)

                B s8 ->
                    (B s8)

                C ->
                    C

        Nothing ->
            let
                l9 =
                    (B p2)
            in
            (A 98)


v10 =
    { a = 58, b = ("s32" ++ "s8") }


v11 : U
v11 =
    (A (37 + 78))


v12 : U
v12 =
    case (Just ("s17" ++ "s73")) of
        Just x13 ->
            (A (String.length "s76"))

        Nothing ->
            if ((16 + 84) < 35) then
                (v3 { a = 97, b = "s64" } "s3")

            else
                v11


v16 p14 p15 =
    case C of
        A n17 ->
            case (Just ("s92" ++ "s10")) of
                Just x19 ->
                    (Just (String.fromInt n17))

                Nothing ->
                    (Just ({ a = 9, b = "s57" }).b)

        B s18 ->
            let
                l20 =
                    60
            in
            (Just s18)

        C ->
            case v12 of
                A n21 ->
                    (Just (String.fromInt 43))

                B s22 ->
                    (Just p15)

                C ->
                    (Just "s74")


v24 : U -> R
v24 p23 =
    v10
