-- expect: reject types
-- expect-region: 24:28-24:29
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
    case (A (List.length [])) of
        A n2 ->
            (String.fromInt 32)

        B s3 ->
            let
                l4 =
                    (s3 ++ 1)
            in
            let
                l5 =
                    (String.length l4)
            in
            "s99"

        C ->
            case (Just (String.fromInt 13)) of
                Just x6 ->
                    "s30"

                Nothing ->
                    (String.fromInt (90 + 92))


v8 : Maybe String -> Bool
v8 p7 =
    (not True)


v11 p9 p10 =
    let
        l12 =
            (B v1)
    in
    (B (String.fromInt 73))


v15 p13 p14 =
    case C of
        A n16 ->
            True

        B s17 ->
            False

        C ->
            (not (False && False))


v19 : String -> List Int
v19 p18 =
    []
