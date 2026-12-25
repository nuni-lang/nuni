-- expect: reject types
-- expect-region: 24:45-24:46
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
    let
        l2 =
            case (Just "s39") of
                Just x3 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = ("s20" ++ 1) }
    in
    if ((66 < 25) && (33 < 22)) then
        if False then
            case (Just ("s83" ++ "s10")) of
                Just x4 ->
                    l2

                Nothing ->
                    { l2 | a = (List.length []) }

        else
            { a = ({ a = 21, b = "s48" }).a, b = ({ a = 40, b = "s18" }).b }

    else
        { a = ({ l2 | a = 92 }).a, b = (String.fromInt 65) }


v5 =
    (List.length [])


v6 : R
v6 =
    { a = (List.length []), b = ("s6" ++ "s64") }


v8 p7 =
    C
