-- expect: reject types
-- expect-region: 24:20-24:23
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    if (({ a = 95, b = "s9" }).a < (String.length "s43")) then
        case C of
            A n2 ->
                (B ({ a = n2, b = "s49" }).b)

            B s3 ->
                (A "x")

            C ->
                (B ({ a = 3, b = "s29" }).b)

    else
        case (B (String.fromInt 22)) of
            A n4 ->
                C

            B s5 ->
                (A (List.length []))

            C ->
                (A 80)


v7 p6 =
    let
        l8 =
            case p6 of
                Just x9 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (B "s25") of
        A n10 ->
            C

        B s11 ->
            v1

        C ->
            case (Just "s83") of
                Just x12 ->
                    v1

                Nothing ->
                    (A 38)


v13 : Bool
v13 =
    (({ a = 77, b = "s7" }).a < (41 + 4))


v15 : String -> U
v15 p14 =
    C


v18 : U -> Bool -> Bool
v18 p16 p17 =
    if False then
        p17

    else
        (not v13)


v21 : List Int -> Int -> U
v21 p19 p20 =
    case C of
        A n22 ->
            C

        B s23 ->
            case v1 of
                A n24 ->
                    v1

                B s25 ->
                    v1

                C ->
                    v1

        C ->
            case (B ({ a = 25, b = "s40" }).b) of
                A n26 ->
                    (v7 Nothing)

                B s27 ->
                    v1

                C ->
                    v1
