-- expect: accept
-- expect-type: v3 : elm/core:Basics.Int -> app:Main.U -> elm/core:Basics.Int
-- expect-type: v6 : t0 -> elm/core:String.String
-- expect-type: v9 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-resolved: v3 = app:Main.B,elm/core:String.fromInt ;
-- expect-resolved: v6 = elm/core:List.length,elm/core:String.fromInt ;
-- expect-resolved: v9 = app:Main.v6,elm/core:Maybe.Just ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> U -> Int
v3 p1 p2 =
    let
        l4 =
            (B (String.fromInt 37))
    in
    p1


v6 p5 =
    (String.fromInt (List.length []))


v9 : R -> Maybe String -> Maybe String
v9 p7 p8 =
    (Just (v6 32))
