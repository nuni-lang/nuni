-- expect: reject types
-- expect-region: 18:13-18:16
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : List Int
v1 =
    [ (35 + "x"), (String.length "s27") ]


v4 p2 p3 =
    (({ a = 60, b = "s48" }).a :: (List.map (\e5 -> 64) v1))


v7 : String -> String
v7 p6 =
    p6


v8 : List Int
v8 =
    if (68 == (26 + 41)) then
        (({ a = 13, b = "s55" }).a :: v1)

    else
        v1


v9 : Bool
v9 =
    let
        l10 =
            v1
    in
    let
        l11 =
            ({ a = 42, b = "s87" }).a
    in
    True
