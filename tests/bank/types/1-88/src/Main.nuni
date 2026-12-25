-- expect: reject types
-- expect-region: 23:15-23:18
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Int
v1 =
    if (53 == 19) then
        let
            l2 =
                { a = 59, b = ("s71" ++ "s30") }
        in
        (98 + "x")

    else
        75


v4 : Int -> R
v4 p3 =
    { a = ({ a = v1, b = "s25" }).a, b = (String.fromInt 92) }


v5 : U
v5 =
    case Nothing of
        Just x6 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x7 ->
                    (A (v1 + 14))

                Nothing ->
                    C
