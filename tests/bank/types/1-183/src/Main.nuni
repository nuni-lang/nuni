-- expect: reject types
-- expect-region: 37:21-37:24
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
    case Nothing of
        Just x4 ->
            { a = ({ a = 72, b = "s36" }).a, b = ("s1" ++ "s54") }

        Nothing ->
            let
                l5 =
                    p1
            in
            { a = (String.length "s32"), b = ({ a = 19, b = "s62" }).b }


v7 : R -> Int
v7 p6 =
    19


v9 p8 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x10 ->
            case (A "x") of
                A n11 ->
                    { a = (46 + n11), b = x10 }

                B s12 ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

                C ->
                    { a = (String.length "s80"), b = x10 }

        Nothing ->
            { a = 79, b = ({ a = 44, b = "s41" }).b }
