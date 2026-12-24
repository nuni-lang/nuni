-- expect: accept
-- expect-type: v1 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v11 : elm/core:Basics.Bool -> elm/core:Basics.Int
-- expect-type: v9 : t0 -> app:Main.U
-- expect-resolved: v1 = app:Main.A,elm/core:Basics.add,elm/core:List.cons,elm/core:List.map ; elm/core:Basics.add(_,_) elm/core:List.cons(elm/core:Basics.add(_,_),_)
-- expect-resolved: v11 = app:Main.C,app:Main.v1,elm/core:Basics.add,elm/core:Basics.not,elm/core:List.length,elm/core:Maybe.Just,elm/core:String.fromInt ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = app:Main.B,elm/core:String.fromInt ;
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
    case (A (39 + 55)) of
        A n2 ->
            case (A n2) of
                A n4 ->
                    [ ({ a = 54, b = "s36" }).a, 56 ]

                B s5 ->
                    []

                C ->
                    (List.map (\e6 -> 64) [ 18, 72 ])

        B s3 ->
            (List.map (\e7 -> e7) [ 91, 79 ])

        C ->
            ((19 + 20) :: [ 32, 51 ])


v9 p8 =
    (B (String.fromInt 7))


v11 p10 =
    case C of
        A n12 ->
            case (Just (String.fromInt 44)) of
                Just x14 ->
                    50

                Nothing ->
                    n12

        B s13 -> if (not p10) then
                (List.length v1)

            else
                ((List.length []) + 98)

        C ->
            75
