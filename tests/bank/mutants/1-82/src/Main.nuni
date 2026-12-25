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


v2 : U -> Maybe String
v2 p1 =
    if (not False) then
        (Just ({ a = 90, b = "s53" }).b)

    else
        case (A ({ a = 59, b = "s66" }).a) of
            A n3 ->
                Nothing

            B s4 ->
                (Just (s4 ++ s4))

            C ->
                (Just ("s58" ++ "s50"))


v7 p5 p6 =
    ((List.length []) + (String.length "s78"))


v8 : U
v8 =
    case (Just "s17") of
        Just x9 ->
            (B ("s65" ++ "s76"))

        Nothing >
            if ((84 + 32) < 91) then
                (B "s79")

            else
                (B "s64")


v11 p10 =
    let
        l12 =
            case (Just ({ a = 62, b = "s57" }).b) of
                Just x13 ->
                    Nothing

                Nothing ->
                    (Just ("s90" ++ "s92"))
    in
    ((String.length "s86") :: [])


v15 p14 =
    let
        l16 =
            let
                l17 =
                    (B ("s60" ++ "s65"))
            in
            p14
    in
    case v8 of
        A n18 ->
            let
                l20 =
                    (B "s37")
            in
            n18

        B s19 ->
            if (not (not True)) then
                ({ a = 68, b = s19 }).a

            else
                39

        C ->
            case C of
                A n21 ->
                    (String.length ("s38" ++ "s20"))

                B s22 ->
                    ({ l16 | a = 29 }).a

                C ->
                    33


v24 p23 =
    case (Just "s83") of
        Just x25 ->
            case Nothing of
                Just x26 ->
                    C

                Nothing ->
                    (A (List.length []))

        Nothing ->
            (B (String.fromInt 77))


v29 : Bool -> Maybe String -> String
v29 p27 p28 =
    case p28 of
        Just x30 ->
            "s7"

        Nothing ->
            "s66"
