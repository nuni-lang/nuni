-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | b String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Int
v2 p1 =
    32


v5 : String -> Maybe String -> R
v5 p3 p4 =
    { a = ({ a = 86, b = "s93" }).a, b = "s14" }


v6 =
    case (Just ("s26" ++ "s91")) of
        Just x7 ->
            ((List.length []) == (List.length []))

        Nothing ->
            (not (44 == 87))
