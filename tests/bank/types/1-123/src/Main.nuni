-- expect: reject types
-- expect-region: 24:33-24:36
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
    case p2 of
        Just x4 ->
            case C of
                A n5 ->
                    { a = (String.length "s89"), b = ({ a = n5, b = x4 }).b }

                B s6 ->
                    { a = (27 + "x"), b = ({ a = 67, b = "s63" }).b }

                C ->
                    { a = (51 + 74), b = x4 }

        Nothing ->
            case (Just "s72") of
                Just x7 ->
                    { a = (String.length x7), b = x7 }

                Nothing ->
                    { a = 30, b = (String.fromInt 39) }


v10 : Maybe String -> Maybe String -> String
v10 p8 p9 =
    let
        l11 =
            (A 28)
    in
    let
        l12 =
            (A 50)
    in
    case (B "s24") of
        A n13 ->
            (String.fromInt (String.length "s63"))

        B s14 ->
            if (not (False && True)) then
                (s14 ++ s14)

            else
                "s78"

        C ->
            ((v3 True Nothing)).b


v16 p15 =
    case Nothing of
        Just x17 ->
            (v3 p15 (Just "s87"))

        Nothing ->
            let
                l18 =
                    ((String.length "s55") :: (80 :: []))
            in
            { a = (List.length []), b = (v10 Nothing Nothing) }


v21 : Bool -> Maybe String -> U
v21 p19 p20 =
    let
        l22 =
            (A 99)
    in
    l22


v24 p23 =
    (v10 (Just "s64") Nothing)


v27 : Int -> R -> R
v27 p25 p26 =
    p26
