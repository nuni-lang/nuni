-- expect: reject types
-- expect-region: 51:5-51:38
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
    if False then
        []

    else
        (List.map (\e2 -> 20) [ 32, 51 ])


v4 p3 =
    (B (String.fromInt 7))


v6 p5 =
    case C of
        A n7 ->
            case (Just (String.fromInt 44)) of
                Just x9 ->
                    50

                Nothing ->
                    n7

        B s8 ->
            if (not p5) then
                (List.length v1)

            else
                ((List.length []) + 98)

        C ->
            75


v11 : Int -> R
v11 p10 =
    { b = ({ a = 54, b = "s92" }).b }


v12 : U
v12 =
    case Nothing of
        Just x13 ->
            C

        Nothing ->
            case (Just "s17") of
                Just x14 ->
                    (B ("s65" ++ "s76"))

                Nothing ->
                    (B (String.fromInt 16))


v15 =
    (v6 False)


v16 : Int
v16 =
    v15
