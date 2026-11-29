-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v17 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-type: v20 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v26 : t0 -> elm/core:String.String
-- expect-type: v28 : t0 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v8 : t0 -> elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v1 = app:Main.B,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:List.map,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v17 = elm/core:Basics.not ;
-- expect-resolved: v20 = app:Main.B,app:Main.C,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ;
-- expect-resolved: v26 = elm/core:String.fromInt ;
-- expect-resolved: v28 = app:Main.A,app:Main.C,app:Main.v17,app:Main.v20,app:Main.v26,app:Main.v8,elm/core:Basics.append,elm/core:Basics.not,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.lt(elm/core:Basics.add(_,_),_)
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
    case (B "s5") of
        A n2 ->
            let
                l4 =
                    (List.map (\e5 -> (String.length "s89")) [])
            in
            { a = (String.length "s98"), b = "s80" }

        B s3 ->
            if True then
                { a = (45 + 84), b = "s53" }

            else
                { a = (List.length []), b = s3 }

        C ->
            { a = (List.length []), b = ("s98" ++ "s19") }


v8 p6 p7 =
    case (Just "s32") of
        Just x9 ->
            if ((54 + 92) < 22) then
                []

            else
                []

        Nothing ->
            case (Just ("s17" ++ "s73")) of
                Just x10 ->
                    (List.map (\e11 -> (List.length [])) (List.map (\e12 -> 76) []))

                Nothing ->
                    (List.map (\e13 -> (p7 + e13)) (List.map (\e14 -> e14) []))


v17 : Int -> Int -> Bool
v17 p15 p16 =
    (not False)


v20 p18 p19 =
    case C of
        A n21 ->
            Nothing

        B s22 ->
            case (B "s92") of
                A n23 ->
                    (Just ({ a = n23, b = "s16" }).b)

                B s24 ->
                    (Just (String.fromInt 95))

                C ->
                    Nothing

        C ->
            (Just "s61")


v26 p25 =
    (String.fromInt 87)


v28 p27 =
    case C of
        A n29 ->
            case (A 84) of
                A n31 ->
                    (v20 (v8 { a = n31, b = "s71" } 38) (v26 "s69"))

                B s32 ->
                    Nothing

                C ->
                    (Just ("s19" ++ "s24"))

        B s30 ->
            Nothing

        C ->
            if (not (v17 29 33)) then
                (Just (v26 "s38"))

            else
                (Just "s83")
