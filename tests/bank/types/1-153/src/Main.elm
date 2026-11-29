-- expect: reject types
-- expect-region: 41:40-41:41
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
    False


v4 : Int -> String -> Int
v4 p2 p3 =
    if v1 then
        p2

    else
        if v1 then
            p2

        else
            p2


v7 : String -> Maybe String -> Maybe String
v7 p5 p6 =
    p6


v9 : U -> Maybe String
v9 p8 =
    if (not v1) then
        case (v7 "s37" (Just ("s41" ++ 1))) of
            Just x10 ->
                (Just ({ a = 94, b = "s49" }).b)

            Nothing ->
                (Just ("s58" ++ "s65"))

    else
        Nothing


v12 p11 =
    case (Just ({ a = 6, b = "s81" }).b) of
        Just x13 ->
            case (Just x13) of
                Just x14 ->
                    { a = 21, b = x13 }

                Nothing ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

        Nothing ->
            case (B (String.fromInt 44)) of
                A n15 ->
                    { a = n15, b = ({ a = 48, b = "s79" }).b }

                B s16 ->
                    { a = (v4 36 s16), b = "s24" }

                C ->
                    { a = (v4 66 "s42"), b = "s27" }
