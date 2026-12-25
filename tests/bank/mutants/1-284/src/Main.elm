-- expect: reject types
-- expect-region: 22:32-22:33
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Bool -> Maybe String
v2 p1 =
    (Just ({ a = 8, b = "s55" }).b)


v5 p3 p4 =
    [ ({ a_ = 67, b = "s18" }).a, (String.length "s63") ]


v6 : Bool
v6 =
    ((False && False) && True)


v7 : R
v7 =
    { a = (String.length "s70"), b = ({ a = 73, b = "s34" }).b }
