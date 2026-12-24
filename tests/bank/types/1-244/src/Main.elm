-- expect: accept
-- expect-type: v10 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Int
-- expect-type: v13 : t0 -> t1 -> elm/core:String.String
-- expect-type: v17 : elm/core:Basics.Int
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v23 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> app:Main.U
-- expect-type: v7 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v10 = ;
-- expect-resolved: v13 = app:Main.B,app:Main.v7,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.lt(_,_)
-- expect-resolved: v17 = app:Main.C,app:Main.v10,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v2 = app:Main.C ;
-- expect-resolved: v23 = app:Main.A,app:Main.C,app:Main.v17,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = elm/core:Basics.lt ; elm/core:Basics.lt(_,_)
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
            ({ a = n3, b = "s24" }).b

        B s4 ->
            "s85"

        C ->
            ({ a = 25, b = "s29" }).b


v7 p5 p6 =
    (({ a = 83, b = "s10" }).a < 50)


v10 : Maybe String -> Maybe String -> Int
v10 p8 p9 =
    8


v13 p11 p12 =
    case (B ({ a = 40, b = "s18" }).b) of
        A n14 ->
            "s18"

        B s15 ->
            let
                l16 =
                    []
            in
            if (v7 (B "s35") Nothing) then
                "s54"

            else
                "s26"

        C ->
            if (not (34 < 25)) then
                "s6"

            else
                (String.fromInt 85)


v17 : Int
v17 =
    case C of
        A n18 ->
            let
                l20 =
                    C
            in
            (List.length [])

        B s19 ->
            (String.length (s19 ++ "s50"))

        C ->
            (v10 (Just "s35") (Just "s14"))


v23 : List Int -> U -> U
v23 p21 p22 =
    case (Just ("s31" ++ "s26")) of
        Just x24 ->
            case (A 16) of
                A n25 ->
                    (A v17)

                B s26 ->
                    C

                C ->
                    C

        Nothing ->
            (A (String.length "s48"))
