-- expect: reject types
-- expect-region: 61:27-61:37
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
    if ((True && False) && True) then
        if ((not True) && (False && True)) then
            (("s37" ++ "s80") ++ "s16")

        else
            "s68"

    else
        "s26"


v3 p2 =
    if (not (55 < 11)) then
        let
            l4 =
                (List.map (\e5 -> 14) [])
        in
        C

    else
        case (Just v1) of
            Just x6 ->
                (A (11 + 95))

            Nothing ->
                (B v1)


v9 : List Int -> R -> String
v9 p7 p8 =
    (String.fromInt (78 + 18))


v11 : Maybe String -> String
v11 p10 =
    case p10 of
        Just x12 ->
            if ((4 + 83) < 81) then
                (v9 (List.map (\e13 -> e13) []) { a = 55, b = x12 })

            else
                (v9 (73 :: []) { a = 93, b = v1 })

        Nothing ->
            (v1 ++ (v9 [] { a = 98 }))


v14 =
    False


v17 : String -> Maybe String -> List Int
v17 p15 p16 =
    case (A ({ a = 23, b = "s75" }).a) of
        A n18 ->
            [ (n18 + n18), ({ a = 38, b = "s82" }).a ]

        B s19 ->
            (List.map (\e20 -> (e20 + 90)) (List.map (\e21 -> 73) []))

        C ->
            case (v3 { a = 3, b = "s51" }) of
                A n22 ->
                    (List.map (\e24 -> (List.length [])) [])

                B s23 ->
                    (96 :: [])

                C ->
                    []


v27 p25 p26 =
    if ((19 + 97) == (String.length v1)) then
        { a = (80 + 88), b = (v9 p26 { a = 41, b = v1 }) }

    else
        { a = (73 + 42), b = v1 }
