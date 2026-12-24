-- expect: reject syntax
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
    case (Just "s93") of
        Just x3 ->
            53

        Nothing ->
            case (A p1) of
                A n4 ->
                    (19 + n4)

                b s5 ->
                    p1

                C ->
                    p1


v8 : Bool -> List Int -> R
v8 p6 p7 =
    let
        l9 =
            []
    in
    case (B "s5") of
        A n10 ->
            let
                l12 =
                    ((v2 n10) :: (44 :: p7))
            in
            { a = 68, b = ({ a = n10, b = "s53" }).b }

        B s11 ->
            let
                l13 =
                    (B s11)
            in
            { a = (List.length l9), b = "s16" }

        C ->
            case Nothing of
                Just x14 ->
                    { a = (v2 8), b = x14 }

                Nothing ->
                    { a = (List.length []), b = ("s78" ++ "s22") }


v15 : R
v15 =
    case (Just "s17") of
        Just x16 ->
            { a = (List.length []), b = ({ a = 76, b = "s82" }).b }

        Nothing ->
            { a = 84, b = "s35" }


v19 p17 p18 =
    p17


v21 p20 =
    let
        l22 =
            case (Just (v15).b) of
                Just x23 ->
                    Nothing

                Nothing ->
                    (Just ("s90" ++ "s92"))
    in
    ((String.length "s86") :: [])


v25 p24 =
    let
        l26 =
            let
                l27 =
                    (B "s53")
            in
            { a = 53, b = ("s87" ++ "s31") }
    in
    let
        l28 =
            case (B ("s16" ++ "s68")) of
                A n29 ->
                    { l26 | a = n29 }

                B s30 ->
                    (v8 (38 == 58) [])

                C ->
                    { a = (List.length []), b = (v19 "s24" "s38") }
    in
    if ((String.length "s66") < (String.length "s33")) then
        (v2 (27 + 83))

    else
        case Nothing of
            Just x31 ->
                30

            Nothing ->
                (List.length [ 8, 20 ])
