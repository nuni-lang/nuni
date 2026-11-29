-- expect: accept
-- expect-type: v12 : elm/core:String.String -> elm/core:String.String
-- expect-type: v3 : t0 -> { t1 | a : elm/core:Basics.Int } -> elm/core:Basics.Bool
-- expect-type: v9 : t0 -> t1 -> { a : elm/core:Basics.Int, b : t0 }
-- expect-resolved: v12 = ;
-- expect-resolved: v3 = app:Main.B,elm/core:Basics.add,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:List.length,elm/core:String.fromInt ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_) elm/core:Basics.lt(_,elm/core:Basics.add(_,_))
-- expect-resolved: v9 = elm/core:List.length ;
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
    let
        l4 =
            case (B (String.fromInt 44)) of
                A n5 ->
                    (50 < (53 + 44))

                B s6 ->
                    (78 == 85)

                C ->
                    ((p2).a < (List.length []))
    in
    l4


v9 p7 p8 =
    let
        l10 =
            (List.length [ 59, 23 ])
    in
    { a = ({ a = l10, b = "s48" }).a, b = ({ a = 64, b = p7 }).b }


v12 : String -> String
v12 p11 =
    p11
