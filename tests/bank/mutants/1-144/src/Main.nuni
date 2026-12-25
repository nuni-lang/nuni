-- expect: reject names
-- expect-region: 106:1-106:4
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
    case (A (List.length [])) of
        A n3 ->
            (Just ("s84" ++ "s32"))

        B s4 ->
            let
                l5 =
                    s4
            in
            let
                l6 =
                    (String.length l5)
            in
            Nothing

        C ->
            let
                l7 =
                    (Just ({ a = 62, b = "s57" }).b)
            in
            case (Just ("s90" ++ "s92")) of
                Just x8 ->
                    (Just (String.fromInt 73))

                Nothing ->
                    l7


v11 p9 p10 =
    let
        l12 =
            (B p9)
    in
    (B (String.fromInt 73))


v15 p13 p14 =
    case C of
        A n16 ->
            True

        B s17 ->
            False

        C ->
            (not True)


v19 p18 =
    let
        l20 =
            case p18 of
                Just x21 ->
                    { a = 53, b = (String.fromInt 25) }

                Nothing ->
                    { a = 38, b = "s28" }
    in
    case (B "s25") of
        A n22 ->
            C

        B s23 ->
            (B "s85")

        C ->
            C


v26 : Maybe String -> Int -> Maybe String
v26 p24 p25 =
    if (v15 (v11 "s20" Nothing) { a = 55, b = "s77" }) then
        (Just (String.fromInt 40))

    else
        case p24 of
            Just x27 ->
                (v2 { a = 92, b = "s67" })

            Nothing ->
                (v2 { a = 54, b = "s66" })


v28 : R
v28 =
    { a = (String.length "s6"), b = ("s25" ++ "s44") }


v28 : R
v28 =
    { a = (String.length "s6"), b = ("s25" ++ "s44") }


v30 : U -> R
v30 p29 =
    { a = (String.length "s90"), b = (v28).b }
