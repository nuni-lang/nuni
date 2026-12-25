-- expect: accept
-- expect-type: v1 : elm/core:Basics.Bool
-- expect-type: v17 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v18 : elm/core:Basics.Int
-- expect-type: v20 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v23 : elm/core:String.String -> t0 -> app:Main.U
-- expect-type: v26 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v7 : t0 -> elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.B,elm/core:Basics.append,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v17 = app:Main.v1 ;
-- expect-resolved: v18 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v20 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v23 = app:Main.B,app:Main.v18,elm/core:String.fromInt ;
-- expect-resolved: v26 = app:Main.C,app:Main.v1,app:Main.v23,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v7 = app:Main.v1,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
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
    case (B ("s80" ++ "s92")) of
        A n2 ->
            False

        B s3 ->
            ((List.length []) < (String.length "s55"))

        C ->
            case (Just "s59") of
                Just x4 ->
                    ((List.length []) == (List.length []))

                Nothing ->
                    False


v7 p5 p6 =
    case (Just "s32") of
        Just x8 ->
            if v1 then
                (List.map (\e9 -> (37 + 22)) [])

            else
                []

        Nothing ->
            case (Just ("s17" ++ "s73")) of
                Just x10 ->
                    (List.map (\e11 -> (List.length [])) (List.map (\e12 -> 76) []))

                Nothing ->
                    (List.map (\e13 -> (p6 + e13)) (List.map (\e14 -> e14) []))


v17 : Int -> Int -> Bool
v17 p15 p16 =
    v1


v18 : Int
v18 =
    (String.length ("s57" ++ "s30"))


v20 : Bool -> R
v20 p19 =
    { a = (1 + 86), b = "s86" }


v23 p21 p22 =
    let
        l24 =
            (B p21)
    in
    (B (String.fromInt v18))


v26 p25 =
    case C of
        A n27 ->
            case (v23 ("s99" ++ "s74") (Just "s86")) of
                A n29 ->
                    Nothing

                B s30 ->
                    (Just ("s71" ++ "s38"))

                C ->
                    (Just "s39")

        B s28 ->
            case C of
                A n31 ->
                    (Just (String.fromInt n31))

                B s32 ->
                    Nothing

                C ->
                    Nothing

        C ->
            if (not v1) then
                (Just "s33")

            else
                (Just ("s9" ++ "s38"))
