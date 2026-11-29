-- expect: accept
-- expect-type: v12 : elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> app:Main.U
-- expect-type: v13 : elm/core:Basics.Bool
-- expect-type: v16 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v23 : t0 -> { a : number1, b : elm/core:String.String }
-- expect-type: v3 : app:Main.U -> app:Main.U -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v12 = app:Main.C ;
-- expect-resolved: v13 = elm/core:Basics.and,elm/core:Basics.lt,elm/core:Basics.not,elm/core:Maybe.Just ; elm/core:Basics.and(_,_) elm/core:Basics.and(_,elm/core:Basics.lt(_,_))
-- expect-resolved: v16 = app:Main.B,app:Main.C,app:Main.v12,app:Main.v13,app:Main.v3,elm/core:Basics.append,elm/core:Basics.lt,elm/core:List.length,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.append(_,_) elm/core:Basics.lt(_,_)
-- expect-resolved: v23 = elm/core:Basics.add,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:Basics.append,elm/core:List.length,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.fromInt ; elm/core:Basics.add(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_) elm/core:Basics.append(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : U -> U -> R
v3 p1 p2 =
    case (B "s78") of
        A n4 ->
            case p2 of
                A n6 ->
                    { a = ({ a = 63, b = "s97" }).a, b = ("s51" ++ "s74") }

                B s7 ->
                    { a = 62, b = ("s28" ++ "s89") }

                C ->
                    { a = (List.length []), b = ("s7" ++ "s30") }

        B s5 ->
            case (Just s5) of
                Just x8 ->
                    { a = (List.length []), b = ("s22" ++ s5) }

                Nothing ->
                    { a = (List.length []), b = (String.fromInt 18) }

        C ->
            case Nothing of
                Just x9 ->
                    { a = ({ a = 32, b = "s35" }).a, b = (String.fromInt 41) }

                Nothing ->
                    { a = (11 + 70), b = (String.fromInt 49) }


v12 : List Int -> R -> U
v12 p10 p11 =
    C


v13 : Bool
v13 =
    if (not (False && False)) then
        case (Just "s47") of
            Just x14 ->
                (False && (21 < 21))

            Nothing ->
                True

    else
        False


v16 p15 =
    let
        l17 =
            case (B (String.fromInt 80)) of
                A n18 ->
                    v13

                B s19 ->
                    (79 < (List.length []))

                C ->
                    True
    in
    let
        l20 =
            (B ("s62" ++ "s66"))
    in
    case Nothing of
        Just x21 ->
            (v3 C (v12 [] { a = 27, b = "s82" }))

        Nothing ->
            p15


v23 p22 =
    let
        l24 =
            []
    in
    { a = (2 + 96), b = (String.fromInt 79) }
