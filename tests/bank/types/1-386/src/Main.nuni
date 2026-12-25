-- expect: accept
-- expect-type: v3 : elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String -> elm/core:Maybe.Maybe elm/core:String.String
-- expect-type: v5 : elm/core:Basics.Int -> { a : elm/core:Basics.Int, b : elm/core:String.String }
-- expect-type: v7 : elm/core:String.String
-- expect-resolved: v3 = elm/core:Maybe.Nothing ;
-- expect-resolved: v5 = elm/core:String.length ;
-- expect-resolved: v7 = ;
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Maybe String -> Maybe String
v3 p1 p2 =
    Nothing


v5 : Int -> R
v5 p4 =
    let
        l6 =
            False
    in
    { a = (String.length "s86"), b = ({ a = 93, b = "s48" }).b }


v7 : String
v7 =
    "s45"
