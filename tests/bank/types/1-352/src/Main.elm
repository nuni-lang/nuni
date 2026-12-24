-- expect: reject types
-- expect-region: 36:21-36:24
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
    True


v4 : R
v4 =
    { a = 79, b = ("s18" ++ "s0") }


v7 p5 p6 =
    case C of
        A n8 ->
            case (Just ("s26" ++ "s91")) of
                Just x10 ->
                    [ 16, (List.length []) ]

                Nothing ->
                    []

        B s9 ->
            [ (13 + "x"), 56 ]

        C ->
            (List.map (\e11 -> 67) [ 48, 66 ])
