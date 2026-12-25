-- expect: reject names
-- expect-region: 60:1-60:3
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
    "s87"


v5 p4 =
    case C of
        A n6 ->
            case (A 84) of
                A n8 ->
                    (Just "s60")

                B s9 ->
                    (Just "s16")

                C ->
                    (Just "s79")

        B s7 ->
            let
                l10 =
                    { p4 | a = ({ p4 | a = 95 }).a }
            in
            case (A 20) of
                A n11 ->
                    (Just (l10).b)

                B s12 ->
                    (Just "s22")

                C ->
                    (Just s7)

        C ->
            case (B "s10") of
                A n13 ->
                    Nothing

                B s14 ->
                    Nothing

                C ->
                    (Just ("s38" ++ "s48"))


v5 p4 =
    case C of
        A n6 ->
            case (A 84) of
                A n8 ->
                    (Just "s60")

                B s9 ->
                    (Just "s16")

                C ->
                    (Just "s79")

        B s7 ->
            let
                l10 =
                    { p4 | a = ({ p4 | a = 95 }).a }
            in
            case (A 20) of
                A n11 ->
                    (Just (l10).b)

                B s12 ->
                    (Just "s22")

                C ->
                    (Just s7)

        C ->
            case (B "s10") of
                A n13 ->
                    Nothing

                B s14 ->
                    Nothing

                C ->
                    (Just ("s38" ++ "s48"))


v15 : List Int
v15 =
    let
        l16 =
            if ((String.length "s48") < (26 + 5)) then
                []

            else
                (18 :: (List.map (\e17 -> e17) []))
    in
    if (({ a = 65, b = "s7" }).a == 3) then
        [ (List.length []), (String.length "s70") ]

    else
        case (B "s25") of
            A n18 ->
                l16

            B s19 ->
                [ ({ a = 59, b = "s17" }).a, 39 ]

            C ->
                l16
