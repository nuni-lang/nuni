-- expect: reject types
-- expect-region: 26:51-26:54
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Bool -> R -> U
v3 p1 p2 =
    let
        l4 =
            { p2 | a = (87 + 37) }
    in
    (A 78)


v6 p5 =
    { a = (String.length "s30"), b = ({ a = (89 + "x"), b = "s1" }).b }


v7 =
    if True then
        False

    else
        (not (55 < 90))


v9 p8 =
    case (Just ("s47" ++ "s93")) of
        Just x10 ->
            case (Just "s87") of
                Just x11 ->
                    x11

                Nothing ->
                    "s50"

        Nothing ->
            "s35"


v14 p12 p13 =
    let
        l15 =
            5
    in
    (v6 (A 58))
