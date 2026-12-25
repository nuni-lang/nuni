-- expect: accept
-- expect-type: v13 : elm/core:List.List t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v17 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v19 : t0 -> elm/core:String.String
-- expect-type: v3 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : elm/core:Basics.Int
-- expect-resolved: v13 = app:Main.v8,elm/core:Basics.add,elm/core:List.cons,elm/core:List.length,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v17 = app:Main.v8 ;
-- expect-resolved: v19 = elm/core:Basics.append,elm/core:String.fromInt ; elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.C,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = app:Main.A,app:Main.v3,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> R -> Maybe String
v3 p1 p2 =
    case C of
        A n4 ->
            if (not True) then
                Nothing

            else
                Nothing

        B s5 ->
            (Just ("s31" ++ "s18"))

        C ->
            let
                l6 =
                    C
            in
            case Nothing of
                Just x7 ->
                    Nothing

                Nothing ->
                    (Just ({ p2 | a = 18 }).b)


v8 =
    case (v3 37 { a = 52, b = "s41" }) of
        Just x9 ->
            case (A (List.length [])) of
                A n10 ->
                    (String.length (String.fromInt n10))

                B s11 ->
                    88

                C ->
                    69

        Nothing ->
            if False then
                (({ a = 63, b = "s6" }).a + (List.length []))

            else
                (String.length ("s97" ++ "s46"))


v13 p12 =
    if False then
        (List.map (\e14 -> (70 + 55)) (38 :: []))

    else
        [ (List.length p12), v8 ]


v17 p15 p16 =
    v8


v19 p18 =
    ((String.fromInt 31) ++ ({ a = 82, b = "s4" }).b)
