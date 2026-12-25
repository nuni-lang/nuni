-- expect: accept
-- expect-type: v13 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v3 : app:Main.U -> t0 -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v6 : elm/core:String.String
-- expect-type: v7 : elm/core:Basics.Int
-- expect-resolved: v13 = ;
-- expect-resolved: v3 = elm/core:List.length ;
-- expect-resolved: v6 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v7 = app:Main.B,app:Main.v6,elm/core:Basics.add,elm/core:List.length,elm/core:String.fromInt,elm/core:String.length ; elm/core:Basics.add(_,_) elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    case p1 of
        A n4 ->
            [ n4, n4 ]

        B s5 ->
            [ 8, (List.length []) ]

        C ->
            []


v6 : String
v6 =
    (({ a = 15, b = "s18" }).b ++ ({ a = 98, b = "s46" }).b)


v7 : Int
v7 =
    let
        l8 =
            (B v6)
    in
    case (B "s35") of
        A n9 ->
            case (B (String.fromInt 70)) of
                A n11 ->
                    (String.length (String.fromInt n9))

                B s12 ->
                    n9

                C ->
                    48

        B s10 ->
            (({ a = 63, b = s10 }).a + 47)

        C ->
            ((List.length []) + 21)


v13 : List Int
v13 =
    []
