-- expect: reject types
-- expect-region: 41:23-41:24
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
    (Just (String.fromInt 25))


v4 p3 =
    if False then
        (p3).a

    else
        (List.length (List.map (\e5 -> e5) []))


v6 =
    let
        l7 =
            ({ a = 91, b = "s88" }).b
    in
    27


v9 : Int -> R
v9 p8 =
    let
        l10 =
            (False && 1)
    in
    { a = (List.length []), b = ({ a = 93, b = "s48" }).b }


v11 : String
v11 =
    "s45"
