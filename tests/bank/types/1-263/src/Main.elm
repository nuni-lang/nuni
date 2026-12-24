-- expect: reject types
-- expect-region: 18:22-18:23
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Bool
v2 p1 =
    if (not (True && 1)) then
        (79 < (List.length []))

    else
        (78 == 85)


v3 =
    C


v5 p4 =
    p4
