-- expect: accept
-- expect-type: v12 : elm/core:Basics.Bool -> { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:String.String
-- expect-type: v3 : t0 -> elm/core:String.String -> elm/core:String.String
-- expect-type: v8 : elm/core:List.List elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-resolved: v12 = ;
-- expect-resolved: v3 = app:Main.A,elm/core:Basics.append ; elm/core:Basics.append(_,_)
-- expect-resolved: v8 = elm/core:Basics.add ; elm/core:Basics.add(_,_)
-- expect-resolved: v9 = elm/core:Basics.append,elm/core:String.length ; elm/core:Basics.append(_,_)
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
            case (A 84) of
                A n5 ->
                    { a = 16, b = ({ a = 86, b = "s67" }).b }

                B s6 ->
                    { a = 48, b = p2 }

                C ->
                    { a = 45, b = ("s17" ++ "s15") }
    in
    p2


v8 : List Int -> R
v8 p7 =
    { a = (3 + 33), b = "s80" }


v9 : R
v9 =
    { a = (String.length "s31"), b = ("s51" ++ "s26") }


v12 : Bool -> R -> String
v12 p10 p11 =
    "s66"
