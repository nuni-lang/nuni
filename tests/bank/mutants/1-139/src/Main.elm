-- expect: reject types
-- expect-region: 85:19-85:23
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
    case p1 of
        A n3 ->
            case C of
                A n5 ->
                    ({ a = 63, b = "s97" }).a

                B s6 ->
                    n3

                C ->
                    2

        B s4 ->
            let
                l7 =
                    (List.length [])
            in
            if (l7 < l7) then
                l7

            else
                ({ a = 31, b = "s18" }).a

        C ->
            let
                l8 =
                    C
            in
            28


v11 p9 p10 =
    case Nothing of
        Just x12 ->
            case Nothing of
                Just x13 ->
                    (p10 + (String.length "s32"))

                Nothing ->
                    ({ a = 6, b = "s73" }).a

        Nothing ->
            p10


v15 p14 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x16 ->
            case C of
                A n17 ->
                    { a = (v11 65 21), b = "s97" }

                B s18 ->
                    { a = (String.length "s15"), b = (String.fromInt 70) }

                C ->
                    { a = (80 + 61), b = "s50" }

        Nothing ->
            if ((List.length p14) == 59) then
                { a = 85, b = ("s99" ++ "s91") }

            else
                { a = 42, b = "s27" }


v20 : Bool -> R
v20 p19 =
    { a = (v11 96 [25]), b = ({ a = 82, b = "s4" }).b }
