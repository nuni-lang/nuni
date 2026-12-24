-- expect: reject types
-- expect-region: 22:26-22:29
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : R -> R
v2 p1 =
    { a = (87 + 37), b = (String.fromInt 76) }


v4 p3 =
    ((v2 { p3 | a = (1 + "x") })).b


v5 =
    if True then
        False

    else
        (not (55 < 90))
