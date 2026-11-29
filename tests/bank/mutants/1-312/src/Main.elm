-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    let
        l2 =
            Nothing
    in
    { a = (List.length []), b = "s54" }


v5 : U -> Bool -> R
v5 p3 p4 =
    case (A (6 + 64)) of
        A n6 ->
            case p3 of
                A n8 ->
                    v1

                B s9 ->
                    v1

                C ->
                    v1

        B s7 ->
            case (A 38) of
                A n10 ->
                    { a = (String.length s7), b = "s50" }

                B s11 ->
                    { v1 | a = ({ v1 | a = 95 }).a }

                C ->
                    v1

        C ->
            case (Just (String.fromInt 60)) of
                Just x12 ->
                    { a = (82 + 89), b = (String.fromInt 7) }

                Nothing ->
                    v1


v13 =
    { a = 60, b = (v1).b }


v14 : String
v14 =
    "s45"


v17 p15 p16 =
    if ((v1).a < (64 + 77)) then
        ((String.length v14) == (String.length v14))

    else
        case (B (String.fromInt 50)) of
            A n18 ->
                True

            p25 B s19 ->
                False

            C ->
                False


v22 p20 p21 =
    let
        l23 =
            if False then
                (Just (String.fromInt p21))

            else
                Nothing
    in
    [ p21, p21 ]


v26 : R -> U -> U
v26 p24 p25 =
    case Nothing of
        Just x27 ->
            (B (p24).b)

        Nothing ->
            p25
