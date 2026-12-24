-- expect: reject types
-- expect-region: 32:47-32:50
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
    let
        l4 =
            let
                l5 =
                    False
            in
            let
                l6 =
                    ((String.length "s89") :: p1)
            in
            case (B ("s80" ++ "s92")) of
                A n7 ->
                    p2

                B s8 ->
                    { a = (List.length ([] ++ "x")), b = "s55" }

                C ->
                    { a = 66, b = "s71" }
    in
    case (Just "s98") of
        Just x9 ->
            []

        Nothing ->
            p1


v10 : String
v10 =
    if ((String.length "s56") < (List.length [])) then
        if ((List.length []) < 24) then
            case (Just ("s17" ++ "s73")) of
                Just x11 ->
                    ({ a = 70, b = "s65" }).b

                Nothing ->
                    (({ a = 49, b = "s73" }).b ++ ("s84" ++ "s32"))

        else
            let
                l12 =
                    ("s79" ++ ({ a = 97, b = "s64" }).b)
            in
            l12

    else
        let
            l13 =
                (Just ({ a = 21, b = "s13" }).b)
        in
        ((String.fromInt 81) ++ "s90")


v15 : R -> String
v15 p14 =
    if (97 < (19 + 37)) then
        let
            l16 =
                p14
        in
        case C of
            A n17 ->
                v10

            B s18 ->
                ({ a = 42, b = s18 }).b

            C ->
                (String.fromInt (String.length v10))

    else
        v10


v20 : Maybe String -> List Int
v20 p19 =
    case Nothing of
        Just x21 ->
            (v3 [ 58, 24 ] { a = 69, b = x21 })

        Nothing ->
            [ (38 + 20), (String.length "s82") ]


v22 =
    False


v24 p23 =
    case (Just v10) of
        Just x25 ->
            case Nothing of
                Just x26 ->
                    C

                Nothing ->
                    (A (34 + 8))

        Nothing ->
            (A (String.length "s21"))


v29 p27 p28 =
    if ((63 < 66) && True) then
        case (Just (v15 { a = 21, b = "s54" })) of
            Just x30 ->
                True

            Nothing ->
                ((String.length "s73") < 25)

    else
        False
