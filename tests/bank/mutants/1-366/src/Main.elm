-- expect: reject types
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
    let
        l2 =
            (List.map (\e3 -> e3) [ 45, 28 ])
    in
    case (Just (String.fromInt 60)) of
        Just x4 ->
            (B (x4 ++ "s89"))

        Nothing ->
            (B "s4")


v6 : R -> List Int
v6 p5 =
    (List.map (\e7 -> 67) [ 48, 66 ])


v9 p8 =
    case (A (String.length "s16")) of
        A n10 ->
            let
                l12 =
                    (v6 { a = 56, b = "s64" })
            in
            { a = ({ a = 20, b = "s80" }).a, b = ("s78" ++ "s98") }

        B s11 ->
            case (B (String.fromInt 50)) of
                A n13 ->
                    { a = n13, b = s11 }

                B s14 ->
                    { a = 66, b = s11 }

                C ->
                    { a = 99, b = ({ a = 57, b = s11 }).b }

        C ->
            let
                l15 =
                    (Just ("s6" ++ "s4"))
            in
            { b = ({ a = 5, b = "s89" }).b }


v18 : R -> Int -> Int
v18 p16 p17 =
    if ((p17 == 66) && True) then
        let
            l19 =
                "s4"
        in
        case C of
            A n20 ->
                (p16).a

            B s21 ->
                37

            C ->
                p17

    else
        case (B (String.fromInt p17)) of
            A n22 ->
                (6 + 98)

            B s23 ->
                (List.length (List.map (\e24 -> e24) []))

            C ->
                ({ p16 | a = 43 }).a
