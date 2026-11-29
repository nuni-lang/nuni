-- expect: reject patterns
-- expect-region: 45:9-50:40
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Maybe String -> Bool -> U
v3 p1 p2 =
    (A 84)


v4 =
    case Nothing of
        Just x5 ->
            "s13"

        Nothing ->
            case (v3 Nothing False) of
                A n6 ->
                    "s94"

                B s7 ->
                    (String.fromInt (List.length []))

                C ->
                    ((String.fromInt 81) ++ "s90")


v9 : R -> String
v9 p8 =
    if (97 < (19 + 37)) then
        let
            l10 =
                p8
        in
        case C of
            A n11 ->
                v4

            B s12 ->
                ({ a = 42, b = s12 }).b

    else
        v4


v14 : Maybe String -> List Int
v14 p13 =
    case Nothing of
        Just x15 ->
            [ ({ a = 68, b = v4 }).a, 39 ]

        Nothing ->
            case C of
                A n16 ->
                    ((String.length "s24") :: [])

                B s17 ->
                    []

                C ->
                    (List.map (\e18 -> (String.length v4)) [ 33, 22 ])


v19 =
    case (Just v4) of
        Just x20 ->
            case Nothing of
                Just x21 ->
                    Nothing

                Nothing ->
                    (Just (v9 { a = 48, b = v4 }))

        Nothing ->
            (Just (String.fromInt 7))
