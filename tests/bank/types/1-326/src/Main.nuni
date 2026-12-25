-- expect: reject types
-- expect-region: 28:34-28:35
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : List Int -> Int -> U
v3 p1 p2 =
    case C of
        A n4 ->
            case C of
                A n6 ->
                    C

                B s7 ->
                    (B s7)

                C ->
                    (B ("s18" ++ 1))

        B s5 ->
            case C of
                A n8 ->
                    (A 61)

                B s9 ->
                    (B s5)

                C ->
                    (A 24)

        C ->
            case C of
                A n10 ->
                    C

                B s11 ->
                    C

                C ->
                    (A (p2 + 9))


v14 p12 p13 =
    if False then
        let
            l15 =
                ((82 + 89) < (89 + 7))
        in
        case Nothing of
            Just x16 ->
                "s80"

            Nothing ->
                ((String.fromInt 93) ++ ("s60" ++ "s67"))

    else
        "s48"


v17 : String
v17 =
    "s45"


v20 p18 p19 =
    if (({ a = 39, b = "s51" }).a < (77 + 89)) then
        let
            l21 =
                [ 64, 78 ]
        in
        (not (31 < 65))

    else
        False
