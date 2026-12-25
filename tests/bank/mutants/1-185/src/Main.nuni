-- expect: reject types
-- expect-region: 57:21-57:42
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Maybe String -> Maybe String
v3 p1 p2 =
    p2


v5 : U -> Maybe String
v5 p4 =
    if (not True) then
        case (B "s24") of
            A n6 ->
                Nothing

            B s7 ->
                (Just ({ a = 63, b = "s11" }).b)

            C ->
                (Just ({ a = 62, b = "s6" }).b)

    else
        case C of
            A n8 ->
                Nothing

            B s9 ->
                Nothing

            C ->
                Nothing


v11 p10 =
    case (Just ({ a = 6, b = "s81" }).b) of
        Just x12 ->
            case (Just x12) of
                Just x13 ->
                    { a = 21, b = x12 }

                Nothing ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

        Nothing ->
            case (B [(String.fromInt 44)]) of
                A n14 ->
                    { a = n14, b = ({ a = 48, b = "s79" }).b }

                B s15 ->
                    { a = (41 + 36), b = "s94" }

                C ->
                    { a = (String.length "s99"), b = "s62" }
