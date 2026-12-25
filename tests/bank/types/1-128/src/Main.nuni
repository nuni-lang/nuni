-- expect: reject types
-- expect-region: 25:74-25:77
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : String -> Maybe String -> Maybe String
v3 p1 p2 =
    let
        l4 =
            case (Just "s73") of
                Just x5 ->
                    (List.map (\e6 -> (List.length [])) (List.map (\e7 -> 76) []))

                Nothing ->
                    (List.map (\e8 -> (e8 + e8)) (List.map (\e9 -> (e9 + "x")) []))
    in
    let
        l10 =
            64
    in
    p2


v11 : Int
v11 =
    (String.length ("s57" ++ "s30"))


v13 : Bool -> R
v13 p12 =
    { a = (1 + 86), b = "s86" }


v16 p14 p15 =
    let
        l17 =
            (B p14)
    in
    (B (String.fromInt v11))


v19 p18 =
    case C of
        A n20 ->
            case (v16 ("s99" ++ "s74") (Just "s18")) of
                A n22 ->
                    (Just ("s79" ++ "s71"))

                B s23 ->
                    (v3 s23 Nothing)

                C ->
                    (Just (String.fromInt n20))

        B s21 ->
            if True then
                (Just (p18).b)

            else
                (v3 (s21 ++ "s64") Nothing)

        C ->
            let
                l24 =
                    C
            in
            case (Just ("s38" ++ "s48")) of
                Just x25 ->
                    Nothing

                Nothing ->
                    Nothing


v28 p26 p27 =
    case (A (List.length [])) of
        A n29 ->
            if (True && (v11 < v11)) then
                "s2"

            else
                (String.fromInt n29)

        B s30 ->
            (s30 ++ ({ p27 | a = v11 }).b)

        C ->
            "s64"


v32 p31 =
    C
