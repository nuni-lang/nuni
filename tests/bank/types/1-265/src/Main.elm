-- expect: accept
-- expect-type: v2 : t0 -> elm/core:String.String
-- expect-type: v5 : elm/core:Basics.Bool -> elm/core:Maybe.Maybe elm/core:String.String -> app:Main.U
-- expect-type: v8 : t0 -> elm/core:String.String
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = app:Main.A ;
-- expect-resolved: v8 = app:Main.v2,elm/core:Basics.add ; elm/core:Basics.add(_,_)
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    ({ a = 48, b = "s79" }).b


v5 : Bool -> Maybe String -> U
v5 p3 p4 =
    let
        l6 =
            (A 99)
    in
    l6


v8 p7 =
    (v2 (31 + 35))
