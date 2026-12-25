-- expect: accept
-- expect-type: v1 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v10 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v16 : t0 -> t1 -> elm/core:String.String
-- expect-type: v19 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v2 : elm/core:Basics.Int
-- expect-type: v21 : app:Main.U
-- expect-type: v7 : t0 -> t1 -> app:Main.U
-- expect-resolved: v1 = elm/core:String.length ;
-- expect-resolved: v10 = app:Main.B,app:Main.v2,elm/core:Basics.lt,elm/core:Maybe.Just,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v16 = elm/core:String.fromInt ;
-- expect-resolved: v19 = elm/core:Basics.lt,elm/core:Maybe.Nothing,elm/core:String.length ; elm/core:Basics.lt(_,_)
-- expect-resolved: v2 = app:Main.C,app:Main.v1,elm/core:Basics.not,elm/core:String.length ;
-- expect-resolved: v21 = app:Main.B,app:Main.C,app:Main.v1,app:Main.v2,app:Main.v7,elm/core:Basics.and,elm/core:Basics.eq,elm/core:Basics.not,elm/core:List.cons,elm/core:Maybe.Just ; elm/core:Basics.and(elm/core:Basics.eq(_,_),_) elm/core:List.cons(_,_)
-- expect-resolved: v7 = app:Main.C ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    { a = (String.length "s70"), b = ({ a = 73, b = "s34" }).b }


v2 : Int
v2 =
    if (not False) then
        18

    else
        case C of
            A n3 ->
                ({ a = 74, b = "s17" }).a

            B s4 ->
                (v1).a

            C ->
                (String.length "s52")


v7 p5 p6 =
    C


v10 : R -> String -> Maybe String
v10 p8 p9 =
    let
        l11 =
            [ (p8).a, ({ p8 | a = 16 }).a ]
    in
    case (B "s80") of
        A n12 ->
            Nothing

        B s13 ->
            if (v2 < (String.length "s66")) then
                Nothing

            else
                (Just s13)

        C ->
            (Just "s17")


v16 p14 p15 =
    (String.fromInt 89)


v19 : Maybe String -> List Int -> Maybe String
v19 p17 p18 =
    if (49 < (String.length "s31")) then
        p17

    else
        case Nothing of
            Just x20 ->
                p17

            Nothing ->
                p17


v21 : U
v21 =
    if False then
        (B "s56")

    else
        let
            l22 =
                (Just "s6")
        in
        if (not False) then
            let
                l23 =
                    { v1 | a = 28 }
            in
            if ((v2 == 66) && True) then
                C

            else
                (v7 l23 (v2 :: []))

        else
            C
