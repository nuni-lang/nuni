-- expect: reject types
-- expect-region: 22:18-22:21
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
    let
        l2 =
            (B ("s50" ++ "s1"))
    in
    ({ a = (24 + "x"), b = "s35" }).a


v4 p3 =
    case (A (List.length [])) of
        A n5 ->
            ((String.length "s58") :: [])

        B s6 ->
            []

        C ->
            [ (63 + 6), p3 ]


v8 p7 =
    case Nothing of
        Just x9 ->
            { a = 97, b = "s45" }

        Nothing ->
            { a = (70 + 55), b = (String.fromInt 61) }


v12 p10 p11 =
    if (not True) then
        let
            l13 =
                C
        in
        case l13 of
            A n14 ->
                { a = v1, b = "s27" }

            B s15 ->
                { a = 74, b = ({ a = v1, b = "s25" }).b }

            C ->
                { a = v1, b = "s13" }

    else
        if (False && True) then
            case (Just "s96") of
                Just x16 ->
                    { a = ({ a = 0, b = "s41" }).a, b = "s48" }

                Nothing ->
                    { a = 14, b = "s26" }

        else
            { a = (List.length []), b = ({ a = 55, b = "s11" }).b }
