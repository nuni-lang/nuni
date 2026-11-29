-- expect: accept
-- expect-type: v2 : t0 -> number1
-- expect-type: v5 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v9 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v2 = ;
-- expect-resolved: v5 = elm/core:String.length ;
-- expect-resolved: v9 = elm/core:Basics.not ;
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
    ({ a = 82, b = "s89" }).a


v5 : R -> Int -> Int
v5 p3 p4 =
    let
        l6 =
            False
    in
    (String.length "s60")


v9 : Maybe String -> String -> Bool
v9 p7 p8 =
    (not False)
