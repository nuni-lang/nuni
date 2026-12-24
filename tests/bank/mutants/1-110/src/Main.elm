-- expect: reject types
-- expect-region: 25:17-25:24
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 p1 =
    (Just "s58")


v3 : String
v3 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (Just) of
                Just x4 ->
                    ({ a = 96, b = x4 }).b

                Nothing ->
                    ({ a = 24, b = "s82" }).b

        else
            (String.fromInt 84)

    else
        if False then
            case Nothing of
                Just x5 ->
                    x5

                Nothing ->
                    (("s3" ++ "s2") ++ "s51")

        else
            let
                l6 =
                    { a = (String.length "s13"), b = "s57" }
            in
            case (Just ("s90" ++ "s92")) of
                Just x7 ->
                    (String.fromInt (String.length "s86"))

                Nothing ->
                    "s86"


v10 p8 p9 =
    let
        l11 =
            (B v3)
    in
    (B (String.fromInt 73))
