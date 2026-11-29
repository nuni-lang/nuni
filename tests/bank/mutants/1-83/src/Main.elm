-- expect: reject types
-- expect-region: 33:26-33:33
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
    Nothing


v6 p4 p5 =
    (not True)


v9 p7 p8 =
    if (True && True) then
        { a = ({ a = 42, b = "s35" }).a, b = p8 }

    else
        { a = (37 + 5), b = p8 }


v11 p10 =
    { a = (String.length ["s75"]), b = ({ a = 71, b = "s78" }).b }
