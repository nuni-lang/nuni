-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v13 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v14 : elm/core:String.String
-- expect-type: v16 : t0 -> app:Main.U
-- expect-type: v18 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Basics.Bool
-- expect-type: v25 : t0 -> t1 -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v9 : t0 -> t1 -> app:Main.U
-- expect-resolved: v1 = app:Main.A,app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.cons,elm/core:List.length,elm/core:List.map,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v13 = ;
-- expect-resolved: v14 = ;
-- expect-resolved: v16 = app:Main.B,app:Main.v14 ;
-- expect-resolved: v18 = app:Main.B,app:Main.C,app:Main.v14,elm/core:Basics.add,elm/core:Basics.eq,elm/core:List.length ; elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,_) elm/core:Basics.eq(_,elm/core:Basics.add(_,_))
-- expect-resolved: v25 = elm/core:Maybe.Just,elm/core:String.fromInt ;
-- expect-resolved: v9 = app:Main.B,app:Main.C,elm/core:String.fromInt ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    if ((List.length []) == (String.length "s86")) then
        if (48 == (String.length "s2")) then
            []

        else
            case (A 3) of
                A n2 ->
                    []

                B s3 ->
                    (List.map (\e4 -> ({ a = e4, b = "s56" }).a) [])

                C ->
                    ((3 + 33) :: [])

    else
        if (98 < (List.length [])) then
            case (B (String.fromInt 50)) of
                A n5 ->
                    []

                B s6 ->
                    [ (String.length s6), (String.length "s95") ]

                C ->
                    []

        else
            []


v9 p7 p8 =
    case C of
        A n10 ->
            C

        B s11 ->
            (B "s4")

        C ->
            (B (String.fromInt 21))


v13 : Int -> R
v13 p12 =
    { a = ({ a = 95, b = "s8" }).a, b = "s61" }


v14 : String
v14 =
    "s31"


v16 p15 =
    (B v14)


v18 : Maybe String -> Bool
v18 p17 =
    case (B v14) of
        A n19 ->
            case C of
                A n21 ->
                    True

                B s22 ->
                    (6 == 98)

                C ->
                    ((List.length []) == n19)

        B s20 ->
            False

        C ->
            ((List.length []) == (60 + 95))


v25 p23 p24 =
    (Just (String.fromInt 2))
