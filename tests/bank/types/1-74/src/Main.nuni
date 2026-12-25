-- expect: accept
-- expect-type: v10 : app:Main.U -> app:Main.U -> app:Main.U
-- expect-type: v11 : app:Main.U
-- expect-type: v17 : elm/core:Maybe.Maybe elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-type: v2 : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v21 : app:Main.U
-- expect-resolved: v10 = app:Main.A,elm/core:String.length ;
-- expect-resolved: v11 = app:Main.A,app:Main.B,app:Main.C,app:Main.v10,elm/core:Basics.append,elm/core:Maybe.Just ; elm/core:Basics.append(_,_)
-- expect-resolved: v17 = app:Main.C,elm/core:Basics.and,elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.and(elm/core:Basics.and(_,_),_) elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.C,elm/core:Basics.not,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v21 = app:Main.B ;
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
    case C of
        A n3 ->
            case (Just (String.fromInt 44)) of
                Just x5 ->
                    50

                Nothing ->
                    n3

        B s4 ->
            if (not p1) then
                (List.length [ 59, 66 ])

            else
                71

        C ->
            case (Just "s98") of
                Just x6 ->
                    (List.length (List.map (\e7 -> 95) []))

                Nothing ->
                    (List.length [])


v10 : U -> U -> U
v10 p8 p9 =
    (A (String.length "s78"))


v11 : U
v11 =
    case (Just ("s17" ++ "s73")) of
        Just x12 ->
            (A 47)

        Nothing ->
            case (v10 (B "s72") C) of
                A n13 ->
                    (v10 (B "s97") C)

                B s14 ->
                    (B s14)

                C ->
                    C


v17 : Maybe String -> R -> Bool
v17 p15 p16 =
    let
        l18 =
            case C of
                A n19 ->
                    "s37"

                B s20 ->
                    ((String.fromInt 10) ++ (String.fromInt 73))

                C ->
                    "s97"
    in
    ((False && False) && True)


v21 =
    (B "s53")
