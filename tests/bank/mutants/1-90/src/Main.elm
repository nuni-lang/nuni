-- expect: reject types
-- expect-region: 34:12-34:25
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
    if False then
        case (B (String.fromInt 19)) of
            A n3 ->
                True

            B s4 ->
                False

            C ->
                (not True)

    else
        False


v6 : Int -> R
v6 p5 =
    { a = ({ b = "s25" }).a, b = (String.fromInt 92) }


v7 : U
v7 =
    case Nothing of
        Just x8 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x9 ->
                    (A ({ a = 96, b = x9 }).a)

                Nothing ->
                    (A 24)


v12 : U -> Bool -> U
v12 p10 p11 =
    if p11 then
        case Nothing of
            Just x13 ->
                p10

            Nothing ->
                v7

    else
        p10
