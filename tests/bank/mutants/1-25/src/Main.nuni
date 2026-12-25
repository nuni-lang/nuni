-- expect: reject patterns
-- expect-region: 27:5-29:45
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    { a = (List.length []), b = ("s25" ++ "s91") }


v4 p2 p3 =
    (Just p2)


v5 : Maybe String
v5 =
    case (v4 "s61" { v1 | a = 49 }) of
        Nothing ->
            (Just ({ a = 63, b = "s48" }).b)
