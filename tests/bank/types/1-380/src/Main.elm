-- expect: accept
-- expect-type: v1 : number0
-- expect-type: v4 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v6 : elm/core:String.String
-- expect-resolved: v1 = ;
-- expect-resolved: v4 = elm/core:String.length ;
-- expect-resolved: v6 = ;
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
    let
        l2 =
            ({ a = 91, b = "s88" }).b
    in
    27


v4 : Int -> R
v4 p3 =
    let
        l5 =
            False
    in
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v6 : String
v6 =
    "s45"
