-- expect: reject patterns
-- expect-region: 30:17-30:21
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
    ((List.length []) :: [ 65, p2 ])


v5 p4 =
    case (Just ({ a = 63, b = "s6" }).b) of
        Just x6 ->
            case C of
                A n7 ->
                    { a = (46 + n7), b = x6 }

                B s8 ->
                    { a = 87, b = ({ a = 15, b = "s92" }).b }

                A n7 ->
                    { a = (String.length "s81"), b = (String.fromInt 38) }

                C ->
                    { a = (String.length "s81"), b = (String.fromInt 38) }

        Nothing ->
            case (Just ({ a = 48, b = "s79" }).b) of
                Just x9 ->
                    { a = (41 + 36), b = "s94" }

                Nothing ->
                    { a = (String.length "s99"), b = "s62" }


v11 p10 =
    p10


v14 p12 p13 =
    let
        l15 =
            (List.length (v3 23 13))
    in
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (v5 [])

        else
            case p13 of
                A n16 ->
                    (v5 (v3 l15 97))

                B s17 ->
                    { a = (String.length "s11"), b = p12 }

                C ->
                    (v5 (v3 l15 9))

    else
        case C of
            A n18 ->
                { a = ({ a = 42, b = "s4" }).a, b = "s47" }

            B s19 ->
                { a = l15, b = ({ a = l15, b = s19 }).b }

            C ->
                { a = (String.length p12), b = (v11 p12) }


v20 =
    case (Just "s37") of
        Just x21 ->
            x21

        Nothing ->
            case C of
                A n22 ->
                    "s81"

                B s23 ->
                    (v11 (v11 "s94"))

                C ->
                    (v11 ("s53" ++ "s6"))
