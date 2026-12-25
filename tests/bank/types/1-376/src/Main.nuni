-- expect: accept
-- expect-type: v11 : t0 -> t1 -> t1
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v17 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v19 : elm/core:Basics.Bool
-- expect-type: v25 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v3 : elm/core:List.List elm/core:Basics.Int -> app:Main.U -> app:Main.U
-- expect-type: v8 : t0 -> t1 -> elm/core:Basics.Bool
-- expect-resolved: v11 = ;
-- expect-resolved: v12 = app:Main.C,app:Main.v3,app:Main.v8,elm/core:List.cons,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.length ; elm/core:List.cons(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v17 = app:Main.B,app:Main.v12,app:Main.v3,app:Main.v8 ;
-- expect-resolved: v19 = app:Main.A,app:Main.C,app:Main.v3,app:Main.v8,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v25 = elm/core:Maybe.Just ;
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v8 = elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> U -> U
v3 p1 p2 =
    case (Just (String.fromInt 60)) of
        Just x4 ->
            (B x4)

        Nothing ->
            let
                l5 =
                    { a = (List.length p1), b = ("s13" ++ "s16") }
            in
            if ((List.length []) < (93 + 48)) then
                p2

            else
                p2


v8 p6 p7 =
    if (({ a = 39, b = "s90" }).a < (64 + 77)) then
        ((String.length "s20") == 64)

    else
        True


v11 p9 p10 =
    p10


v12 =
    case C of
        A n13 ->
            if (v8 (v3 [] C) []) then
                []

            else
                ((String.length "s71") :: [])

        B s14 ->
            let
                l15 =
                    (Just "s4")
            in
            [ ({ a = 21, b = "s89" }).a, 14 ]

        C ->
            (List.map (\e16 -> ({ a = 8, b = "s2" }).a) (66 :: []))


v17 =
    let
        l18 =
            if (v8 (B "s72") v12) then
                (v3 [] (B "s5"))

            else
                (B "s44")
    in
    v12


v19 =
    case (Just (String.fromInt 62)) of
        Just x20 ->
            False

        Nothing ->
            case (v3 (13 :: []) (A 60)) of
                A n21 ->
                    (n21 < (List.length []))

                B s22 ->
                    (v8 C (List.map (\e23 -> 29) []))

                C ->
                    False


v25 : Maybe String -> Maybe String
v25 p24 =
    (Just ({ a = 18, b = "s94" }).b)
