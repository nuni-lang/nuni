-- expect: reject patterns
-- expect-region: 54:9-54:17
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
    p1


v6 p4 p5 =
    let
        l7 =
            if (True && False) then
                (v3 { a = 83, b = "s43" } (91 < 1))

            else
                { a = 44, b = ("s6" ++ p5) }
    in
    case (Just (String.fromInt 62)) of
        Just x8 ->
            []

        Nothing ->
            case (B (String.fromInt 8)) of
                A n9 ->
                    (List.map (\e11 -> (95 + 53)) [ n9, 14 ])

                B s10 ->
                    (71 :: [])

                C ->
                    (List.map (\e12 -> (String.length "s74")) (List.map (\e13 -> 71) []))


v15 p14 =
    case (Just ({ a = 84, b = "s4" }).b) of
        Just x16 ->
            let
                l17 =
                    C
            in
            Nothing

        Just x16 ->
            let
                l17 =
                    C
            in
            Nothing

        Nothing ->
            Nothing


v19 p18 =
    case (Just (String.fromInt 69)) of
        Just x20 ->
            case Nothing of
                Just x21 ->
                    { a = (String.length x20), b = ("s97" ++ "s9") }

                Nothing ->
                    { a = (List.length []), b = (String.fromInt 13) }

        Nothing ->
            let
                l22 =
                    ("s14" ++ ("s26" ++ "s30"))
            in
            { a = (65 + 53), b = "s40" }
