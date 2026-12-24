-- expect: accept
-- expect-type: v3 : elm/core:String.String -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int
-- expect-type: v4 : elm/core:List.List elm/core:Basics.Int
-- expect-type: v7 : t0 -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Bool
-- expect-resolved: v3 = ;
-- expect-resolved: v4 = ;
-- expect-resolved: v7 = app:Main.B,app:Main.v3,elm/core:Basics.eq,elm/core:Basics.lt,elm/core:Basics.not,elm/core:String.fromInt ; elm/core:Basics.eq(_,_) elm/core:Basics.lt(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R = { a : Int
    , b : String
    }


v3 : String -> R -> Int
v3 p1 p2 =
    ({ p2 | a = 21 }).a


v4 : List Int
v4 =
    []


v7 p5 p6 =
    let
        l8 =
            case (B (String.fromInt 44)) of
                A n9 ->
                    (50 < (v3 "s53" { p6 | a = n9 }))

                B s10 ->
                    (not (89 == 99))

                C ->
                    True
    in
    l8
