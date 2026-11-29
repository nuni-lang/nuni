-- expect: reject types
-- expect-region: 45:24-45:27
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 p1 p2 =
    let
        l4 =
            case (Just "s93") of
                Just x5 ->
                    { a = 53, b = "s64" }

                Nothing ->
                    { a = 18, b = (String.fromInt p1) }
    in
    let
        l6 =
            (79 :: [])
    in
    (Just ("s19" ++ "s20"))


v7 : Maybe String
v7 =
    let
        l8 =
            case (B "s5") of
                A n9 ->
                    C

                B s10 ->
                    (B (String.fromInt 53))

                C ->
                    (A "x")
    in
    case l8 of
        A n11 ->
            case (A n11) of
                A n13 ->
                    Nothing

                B s14 ->
                    Nothing

                C ->
                    Nothing

        B s12 ->
            (Just s12)

        C ->
            case (A ({ a = 59, b = "s66" }).a) of
                A n15 ->
                    Nothing

                B s16 ->
                    (Just s16)

                C ->
                    (v3 (List.length []) 58)


v17 : String
v17 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (v3 (69 + 27) (List.length [])) of
                Just x18 ->
                    ({ a = 24, b = "s49" }).b

                Nothing ->
                    (String.fromInt 84)

        else
            if False then
                ("s79" ++ ({ a = 97, b = "s64" }).b)

            else
                "s3"

    else
        "s51"


v21 p19 p20 =
    case C of
        A n22 ->
            Nothing

        B s23 ->
            v7

        C ->
            if (not (1 == 73)) then
                v7

            else
                (Just ({ a = 9, b = "s57" }).b)


v25 : Bool -> U
v25 p24 =
    (B "s49")


v26 =
    let
        l27 =
            (B (v17 ++ v17))
    in
    (v25 (False && False))


v29 : String -> List Int
v29 p28 =
    []
