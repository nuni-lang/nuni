-- expect: accept
-- expect-type: v1 : app:Main.U
-- expect-type: v13 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v15 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v9 : t0 -> t1 -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v1 = app:Main.A,app:Main.B,app:Main.C,elm/core:Basics.lt,elm/core:List.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v13 = ;
-- expect-resolved: v15 = app:Main.C,app:Main.v13,app:Main.v9,elm/core:Basics.add,elm/core:Maybe.Just,elm/core:Maybe.Nothing ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = elm/core:Basics.append,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    case C of
        A n2 ->
            case (B ({ a = n2, b = "s63" }).b) of
                A n4 ->
                    C

                B s5 ->
                    (A n2)

                C ->
                    C

        B s3 ->
            let
                l6 =
                    (List.length [])
            in
            if (l6 < l6) then
                C

            else
                C

        C ->
            (A (List.length []))


v9 p7 p8 =
    case Nothing of
        Just x10 ->
            { a = ({ a = 72, b = "s36" }).a, b = ("s1" ++ "s54") }

        Nothing ->
            let
                l11 =
                    p7
            in
            { a = (String.length "s32"), b = ({ a = 19, b = "s62" }).b }


v13 : R -> Int
v13 p12 =
    19


v15 p14 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x16 ->
            case C of
                A n17 ->
                    { a = 46, b = "s21" }

                B s18 ->
                    { a = (v13 { a = 87, b = "s45" }), b = ({ a = 92, b = "s70" }).b }

                C ->
                    { a = (61 + 38), b = ({ a = 33, b = x16 }).b }

        Nothing ->
            (v9 Nothing "s78")
