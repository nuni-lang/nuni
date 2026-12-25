-- expect: reject types
-- expect-region: 26:20-26:38
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    (B (String.fromInt 92))


v3 p2 =
    "s94"


v4 =
    (String.length [("s47" ++ "s65")])


v5 : R
v5 =
    { a = (32 + v4), b = (v3 v1) }


v6 : Int
v6 =
    v4


v7 : Int
v7 =
    (String.length "s57")
