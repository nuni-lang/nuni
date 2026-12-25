-- expect: reject types
-- expect-region: 21:13-21:16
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
    let
        l2 =
            { a = (String.length "s62"), b = ("s37" ++ "s7") }
    in
    case (A "x") of
        A n3 ->
            if ((1 + 86) == 16) then
                ((l2).a < n3)

            else
                True

        B s4 ->
            (False && (not False))

        C ->
            ((85 < 43) && (True && True))


v5 =
    (Just ("s80" ++ "s16"))


v6 =
    let
        l7 =
            case v5 of
                Just x8 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (A (List.length [])) of
        A n9 ->
            case (B ({ a = n9, b = "s85" }).b) of
                A n11 ->
                    l7

                B s12 ->
                    l7

                C ->
                    { l7 | a = (List.length []) }

        B s10 ->
            { a = ({ a = 21, b = "s41" }).a, b = (String.fromInt 40) }

        C ->
            case v5 of
                Just x13 ->
                    { a = (36 + 92), b = (String.fromInt 7) }

                Nothing ->
                    l7


v15 : Bool -> U
v15 p14 =
    (A (List.length []))


v18 p16 p17 =
    77


v19 =
    "s18"
