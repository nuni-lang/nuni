-- expect: accept
-- expect-type: v1 : elm/core:String.String
-- expect-type: v4 : { a : elm/core:Basics.Int, b : elm/core:String.String } -> elm/core:Basics.Int -> elm/core:Basics.Int
-- expect-type: v8 : elm/core:Maybe.Maybe elm/core:String.String -> elm/core:String.String -> elm/core:Basics.Bool
-- expect-resolved: v1 = ;
-- expect-resolved: v4 = app:Main.v1,elm/core:String.length ;
-- expect-resolved: v8 = elm/core:Basics.not ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 =
    ({ a = 82, b = "s89" }).b


v4 : R -> Int -> Int
v4 p2 p3 =
    let
        l5 =
            False
    in
    (String.length v1)


v8 : Maybe String -> String -> Bool
v8 p6 p7 =
    (not False)
