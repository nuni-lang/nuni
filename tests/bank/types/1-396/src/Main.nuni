-- expect: reject types
-- expect-region: 22:17-22:20
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : String
v1 =
    "s13"


v3 p2 =
    { a = (60 + "x"), b = ("s66" ++ v1) }


v4 =
    ((String.length "s15") == ({ a = 31, b = v1 }).a)


v6 p5 =
    ((String.length v1) + (String.length v1))


v9 p7 p8 =
    p8
