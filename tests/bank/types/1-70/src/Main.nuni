-- expect: accept
-- expect-type: v3 : elm/core:List.List elm/core:Basics.Int -> elm/core:Basics.Bool -> elm/core:String.String
-- expect-type: v4 : app:Main.U
-- expect-type: v9 : elm/core:Basics.Int -> elm/core:Basics.Int -> elm/core:Basics.Bool
-- expect-resolved: v3 = elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v4 = app:Main.A,app:Main.B,app:Main.C ;
-- expect-resolved: v9 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> Bool -> String
v3 p1 p2 =
    ("s79" ++ ({ a = 61, b = "s53" }).b)


v4 : U
v4 =
    if True then
        let
            l5 =
                ({ a = 53, b = "s53" }).b
        in
        let
            l6 =
                (B l5)
        in
        (A 98)

    else
        C


v9 : Int -> Int -> Bool
v9 p7 p8 =
    True
