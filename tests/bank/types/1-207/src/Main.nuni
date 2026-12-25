-- expect: reject types
-- expect-region: 23:49-23:52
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
    (({ a = 32, b = "s11" }).a < (List.length []))


v4 p2 p3 =
    case p2 of
        A n5 ->
            { a = n5, b = (String.fromInt (63 + "x")) }

        B s6 ->
            { a = p3, b = ("s46" ++ s6) }

        C ->
            { a = p3, b = ({ a = 87, b = "s15" }).b }


v8 : R -> List Int
v8 p7 =
    ((61 + 38) :: (List.map (\e9 -> 33) []))


v12 : U -> Int -> U
v12 p10 p11 =
    p10


v15 p13 p14 =
    66
