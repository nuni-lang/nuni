-- expect: reject types
-- expect-region: 18:27-18:28
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : Int -> R
v2 p1 =
    { a = ({ b = "s25" }).a, b = (String.fromInt 92) }


v3 : U
v3 =
    case Nothing of
        Just x4 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x5 ->
                    (A ({ a = 96, b = x5 }).a)

                Nothing ->
                    (A 24)


v8 : U -> Bool -> U
v8 p6 p7 =
    if p7 then
        case Nothing of
            Just x9 ->
                p6

            Nothing ->
                v3

    else
        p6
