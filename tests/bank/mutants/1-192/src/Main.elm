-- expect: reject patterns
-- expect-region: 69:17-69:25
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v2 : String -> Bool
v2 p1 =
    ((String.length "s83") == (String.length "s57"))


v4 : Bool -> U
v4 p3 =
    (B "s53")


v6 p5 =
    let
        l7 =
            (B (String.fromInt 22))
    in
    if (v2 "s60") then
        case Nothing of
            Just x8 ->
                ((String.fromInt 38) ++ x8)

            Nothing ->
                ((String.fromInt 58) ++ ("s19" ++ "s24"))

    else
        "s28"


v11 : U -> Bool -> Int
v11 p9 p10 =
    case p9 of
        A n12 ->
            n12

        B s13 ->
            case (Just s13) of
                Just x14 ->
                    (30 + (26 + 38))

                Nothing ->
                    (List.length [])

        C ->
            (String.length (String.fromInt 7))


v17 : Maybe String -> List Int -> List Int
v17 p15 p16 =
    case C of
        A n18 ->
            case p15 of
                Just x20 ->
                    [ n18, 67 ]

                Just x20 ->
                    [ n18, 67 ]

                Nothing ->
                    [ n18, n18 ]

        B s19 ->
            (List.map (\e21 -> (String.length s19)) p16)

        C ->
            case (v4 (v2 "s17")) of
                A n22 ->
                    []

                B s23 ->
                    p16

                C ->
                    (List.map (\e24 -> e24) [ 40, 24 ])
