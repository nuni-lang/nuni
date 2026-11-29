-- expect: accept
-- expect-type: v12 : app:Main.U -> app:Main.U -> app:Main.U
-- expect-type: v13 : app:Main.U
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v23 : app:Main.U
-- expect-type: v25 : t0 -> elm/core:String.String
-- expect-type: v3 : t0 -> elm/core:Basics.Bool -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v12 = app:Main.A,elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v13 = app:Main.A,app:Main.B,app:Main.C,app:Main.v12,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v19 = app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_)
-- expect-resolved: v23 = app:Main.B ;
-- expect-resolved: v25 = app:Main.v12,app:Main.v13,app:Main.v23,elm/core:String.fromInt ;
-- expect-resolved: v3 = app:Main.C,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ;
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
            (List.map (\e6 -> (List.length [])) [])

        B s5 ->
            if p2 then
                []

            else
                (List.map (\e7 -> (List.length [])) [ 55, 53 ])

        C ->
            let
                l8 =
                    p2
            in
            case (Just "s98") of
                Just x9 ->
                    [ (List.length []), 50 ]

                Nothing ->
                    []


v12 : U -> U -> U
v12 p10 p11 =
    (A (37 + 78))


v13 : U
v13 =
    case (Just ("s17" ++ "s73")) of
        Just x14 ->
            (A 47)

        Nothing ->
            case (v12 (B "s72") C) of
                A n15 ->
                    (v12 (B "s97") C)

                B s16 ->
                    (B s16)

                C ->
                    C


v19 : Maybe String -> R -> Bool
v19 p17 p18 =
    let
        l20 =
            case C of
                A n21 ->
                    "s37"

                B s22 ->
                    ((String.fromInt 10) ++ (String.fromInt 73))

                C ->
                    "s97"
    in
    ((False && False) && True)


v23 =
    (B "s53")


v25 p24 =
    let
        l26 =
            (v12 v13 v23)
    in
    (String.fromInt 80)
