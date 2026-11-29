-- expect: accept
-- expect-type: v12 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v18 : elm/core:Basics.Bool
-- expect-type: v2 : app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v22 : elm/core:String.String
-- expect-type: v29 : t0 -> t1 -> elm/core:Basics.Int
-- expect-type: v3 : app:Main.U
-- expect-type: v7 : elm/core:List.List elm/core:Basics.Int -> elm/core:List.List elm/core:Basics.Int
-- expect-resolved: v12 = app:Main.A,app:Main.C,app:Main.v2,app:Main.v7,elm/core:Basics.add,elm/core:List.cons,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:List.cons(_,_)
-- expect-resolved: v18 = app:Main.v2,app:Main.v3,elm/core:Basics.add,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_)
-- expect-resolved: v2 = ;
-- expect-resolved: v22 = app:Main.B,app:Main.v12,app:Main.v3,elm/core:String.fromInt ;
-- expect-resolved: v29 = app:Main.C,elm/core:Basics.add,elm/core:Basics.append,elm/core:Maybe.Just,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_)
-- expect-resolved: v3 = app:Main.B,app:Main.C,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = elm/core:Basics.lt,elm/core:List.cons,elm/core:List.map,elm/core:String.length ; elm/core:Basics.lt(_,_) elm/core:List.cons(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : U -> R
v2 p1 =
    { a = ({ a = 18, b = "s17" }).a, b = "s39" }


v3 : U
v3 =
    case (B ("s38" ++ "s87")) of
        A n4 ->
            C

        B s5 ->
            (B s5)

        C ->
            C


v7 : List Int -> List Int
v7 p6 =
    if (18 < (String.length "s45")) then
        if False then
            let
                l8 =
                    "s31"
            in
            (List.map (\e9 -> e9) (14 :: p6))

        else
            []

    else
        (List.map (\e10 -> e10) [ 48, 66 ])


v12 p11 =
    case (A (String.length "s16")) of
        A n13 ->
            let
                l15 =
                    (v7 (n13 :: []))
            in
            { a = (n13 + n13), b = ({ a = 49, b = "s37" }).b }

        B s14 ->
            let
                l16 =
                    (List.length [])
            in
            case Nothing of
                Just x17 ->
                    (v2 C)

                Nothing ->
                    { a = ({ a = 56, b = s14 }).a, b = ({ a = 71, b = s14 }).b }

        C ->
            { a = 6, b = "s29" }


v18 =
    let
        l19 =
            case v3 of
                A n20 ->
                    { a = (67 + 8), b = "s61" }

                B s21 ->
                    (v2 v3)

                C ->
                    { a = (String.length "s39"), b = (String.fromInt 0) }
    in
    True


v22 : String
v22 =
    case v3 of
        A n23 ->
            case (B (String.fromInt n23)) of
                A n25 ->
                    ((v12 True)).b

                B s26 ->
                    ({ a = 62, b = "s94" }).b

                C ->
                    "s53"

        B s24 ->
            "s77"

        C ->
            ({ a = 26, b = "s64" }).b


v29 p27 p28 =
    case C of
        A n30 ->
            (String.length "s89")

        B s31 ->
            (String.length ({ a = 74, b = "s76" }).b)

        C ->
            let
                l32 =
                    (Just ({ a = 81, b = "s18" }).b)
            in
            case (Just ("s57" ++ "s10")) of
                Just x33 ->
                    ((String.length "s83") + ({ a = 33, b = "s78" }).a)

                Nothing ->
                    16
