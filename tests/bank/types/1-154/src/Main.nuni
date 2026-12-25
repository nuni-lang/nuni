-- expect: reject types
-- expect-region: 24:29-24:32
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : Bool
v1 =
    if False then
        case Nothing of
            Just x2 ->
                False

            Nothing ->
                (64 < (34 + "x"))

    else
        False


v3 : Int
v3 =
    (String.length ("s57" ++ "s30"))


v5 : Bool -> R
v5 p4 =
    { a = (1 + 86), b = "s86" }


v8 p6 p7 =
    let
        l9 =
            (B p6)
    in
    (B (String.fromInt v3))


v11 p10 =
    case C of
        A n12 ->
            case (v8 ("s99" ++ "s74") (Just "s86")) of
                A n14 ->
                    Nothing

                B s15 ->
                    (Just ("s71" ++ "s38"))

                C ->
                    (Just "s39")

        B s13 ->
            case C of
                A n16 ->
                    (Just (String.fromInt n16))

                B s17 ->
                    Nothing

                C ->
                    Nothing

        C ->
            if ((not False) && True) then
                (Just "s9")

            else
                (Just (String.fromInt v3))


v18 : U
v18 =
    (A (List.length []))
