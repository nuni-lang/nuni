-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v16 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : t0 -> elm/core:List.List number1
-- expect-type: v6 : elm/core:String.String -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v1 = elm/core:Basics.and ; elm/core:Basics.and(elm/core:Basics.and(_,_),_)
-- expect-resolved: v16 = app:Main.C,app:Main.v6,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v3 = elm/core:List.cons ; elm/core:List.cons(_,_)
-- expect-resolved: v6 = app:Main.A,app:Main.B,app:Main.v1,elm/core:Basics.add,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.and(elm/core:Basics.eq(_,_),elm/core:Basics.and(_,_))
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
    ((False && False) && True)


v3 p2 =
    (40 :: [])


v6 : String -> String -> Bool
v6 p4 p5 =
    case (B p5) of
        A n7 ->
            v1

        B s8 ->
            let
                l9 =
                    (Just p4)
            in
            case (A (37 + 5)) of
                A n10 ->
                    v1

                B s11 ->
                    ((41 == 54) && (False && v1))

                C ->
                    v1

        C ->
            case (B "s63") of
                A n12 ->
                    True

                B s13 ->
                    v1

                C ->
                    True


v16 : Int -> R -> Maybe String
v16 p14 p15 =
    case C of
        A n17 ->
            if (v6 "s7" "s26") then
                (Just ("s0" ++ "s31"))

            else
                (Just (String.fromInt 98))

        B s18 ->
            case Nothing of
                Just x19 ->
                    Nothing

                Nothing ->
                    (Just ({ a = 18, b = "s1" }).b)

        C ->
            (Just ("s24" ++ "s35"))
