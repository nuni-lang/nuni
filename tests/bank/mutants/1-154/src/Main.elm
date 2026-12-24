-- expect: reject syntax
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , , b : String
    }


v2 : Int -> U
v2 p1 =
    if False then
        case Nothing of
            Just x3 ->
                C

            Nothing ->
                C

    else
        (B ("s3" ++ "s2"))


v6 : Maybe String -> R -> Bool
v6 p4 p5 =
    let
        l7 =
            case C of
                A n8 ->
                    ((String.fromInt 40) ++ ({ p5 | a = 1 }).b)

                B s9 ->
                    s9

                C ->
                    (String.fromInt (String.length "s75"))
    in
    ((String.length l7) < 60)


v11 p10 =
    case (v2 ({ a = 29, b = "s61" }).a) of
        A n12 ->
            case C of
                A n14 ->
                    p10

                B s15 ->
                    p10

                C ->
                    C

        B s13 ->
            case Nothing of
                Just x16 ->
                    (B (String.fromInt 38))

                Nothing ->
                    p10

        C ->
            case C of
                A n17 ->
                    (B ("s38" ++ "s20"))

                B s18 ->
                    (A (List.length []))

                C ->
                    (v2 (29 + 9))


v20 p19 =
    let
        l21 =
            if True then
                (v2 (List.length []))

            else
                C
    in
    (Just ({ a = 55, b = "s77" }).b)


v24 : Bool -> Maybe String -> String
v24 p22 p23 =
    case p23 of
        Just x25 ->
            "s7"

        Nothing ->
            "s66"


v28 p26 p27 =
    ({ a = 21, b = "s54" }).a


v30 : R -> Bool
v30 p29 =
    ((List.length []) < (v28 "s64" False))
