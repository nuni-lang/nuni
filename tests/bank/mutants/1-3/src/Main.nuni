-- expect: accept
-- expect-type: v3 : { t0 | a : t1 } -> elm/core:List.List t1 -> elm/core:List.List t1
-- expect-type: v6 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:List.List elm/core:Basics.Int
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:List.List elm/core:Basics.Int -> elm/core:String.String
-- expect-resolved: v3 = elm/core:List.cons ; elm/core:List.cons(_,_)
-- expect-resolved: v6 = app:Main.v3 ;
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


v3 p1 p2 =
     ((p1).a :: p2)


v6 : String -> Maybe String -> List Int
v6 p4 p5 =
    (v3 { a = 67, b = "s2" } (v3 { a = 91, b = p4 } []))


v9 : R -> List Int -> String
v9 p7 p8 =
    "s15"
