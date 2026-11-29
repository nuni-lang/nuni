-- expect: reject names
-- expect-region: 101:1-101:4
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : R
v1 =
    { a = 79, b = ("s18" ++ "s0") }


v4 p2 p3 =
    case C of
        A n5 ->
            case (Just ("s26" ++ "s91")) of
                Just x7 ->
                    [ 16, (List.length []) ]

                Nothing ->
                    []

        B s6 ->
            [ (56 + 58), (String.length p2) ]

        C ->
            let
                l8 =
                    True
            in
            []


v11 : List Int -> Maybe String -> U
v11 p9 p10 =
    if False then
        (B (v1).b)

    else
        case (Just "s77") of
            Just x12 ->
                (B (v1).b)

            Nothing ->
                (B "s98")


v15 p13 p14 =
    p14


v16 =
    case C of
        A n17 ->
            if (({ v1 | a = 23 }).a < (String.length "s71")) then
                []

            else
                []

        B s18 ->
            [ (29 + 46), 11 ]

        C ->
            let
                l19 =
                    { v1 | a = 52 }
            in
            (List.map (\e20 -> (List.length [])) [ 20, 8 ])


v23 p21 p22 =
    let
        l24 =
            if (True && False) then
                v1

            else
                { a = (v1).a, b = p22 }
    in
    if (83 == (List.length [])) then
        case (Just ({ l24 | a = 53 }).b) of
            Just x25 ->
                v16

            Nothing ->
                (List.map (\e26 -> (List.length [])) (List.map (\e27 -> 97) v16))

    else
        [ (String.length "s91"), ({ a = 74, b = "s76" }).a ]


v23 p21 p22 =
    let
        l24 =
            if (True && False) then
                v1

            else
                { a = (v1).a, b = p22 }
    in
    if (83 == (List.length [])) then
        case (Just ({ l24 | a = 53 }).b) of
            Just x25 ->
                v16

            Nothing ->
                (List.map (\e26 -> (List.length [])) (List.map (\e27 -> 97) v16))

    else
        [ (String.length "s91"), ({ a = 74, b = "s76" }).a ]


v29 : Maybe String -> Int
v29 p28 =
    case (Just ({ v1 | a = 11 }).b) of
        Just x30 ->
            case Nothing of
                Just x31 ->
                    95

                Nothing ->
                    75

        Nothing ->
            if (({ a = 33, b = "s69" }).a < ({ a = 80, b = "s5" }).a) then
                70

            else
                (String.length "s39")
