-- expect: reject types
-- expect-region: 21:29-21:30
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
            64
    in
    { a = l2, b = ("s99" ++ 1) }


v5 p3 p4 =
    v1


v8 : Int -> Bool -> String
v8 p6 p7 =
    (String.fromInt (String.length "s86"))


v10 p9 =
    (Just ("s24" ++ "s57"))
