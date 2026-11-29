-- expect: reject types
-- expect-region: 31:34-31:37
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
    { a = p1, b = ("s99" ++ "s91") }


v4 : Maybe String
v4 =
    (Just (String.fromInt 77))


v5 : List Int
v5 =
    [ (25 + 27), (List.length []) ]


v6 =
    (String.fromInt ({ a = (19 + "x"), b = "s60" }).a)


v7 : U
v7 =
    if ((not True) && (False && True)) then
        (A (String.length v6))

    else
        if (68 == (26 + 41)) then
            (B ({ a = 15, b = "s55" }).b)

        else
            C


v9 : Bool -> List Int
v9 p8 =
    v5
