-- expect: reject names
-- expect-region: 49:1-49:3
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
    case (B "s5") of
        A n3 ->
            let
                l5 =
                    ((String.length "s97") :: [])
            in
            case (B ("s80" ++ "s92")) of
                A n6 ->
                    l5

                B s7 ->
                    (n3 :: [])

                C ->
                    (n3 :: [])

        B s4 ->
            case (Just s4) of
                Just x8 ->
                    []

                Nothing ->
                    [ (List.length p1), ({ a = 41, b = "s25" }).a ]

        C ->
            if (not (37 == 78)) then
                p1

            else
                []


v2 p1 =
    case (B "s5") of
        A n3 ->
            let
                l5 =
                    ((String.length "s97") :: [])
            in
            case (B ("s80" ++ "s92")) of
                A n6 ->
                    l5

                B s7 ->
                    (n3 :: [])

                C ->
                    (n3 :: [])

        B s4 ->
            case (Just s4) of
                Just x8 ->
                    []

                Nothing ->
                    [ (List.length p1), ({ a = 41, b = "s25" }).a ]

        C ->
            if (not (37 == 78)) then
                p1

            else
                []


v9 =
    (String.length (String.fromInt 70))


v12 : R -> Maybe String -> Maybe String
v12 p10 p11 =
    (Just ("s84" ++ "s32"))


v14 p13 =
    Nothing


v17 : Int -> Bool -> Int
v17 p15 p16 =
    p15


v20 p18 p19 =
    case C of
        A n21 ->
            Nothing

        B s22 ->
            case (B "s92") of
                A n23 ->
                    (Just (String.fromInt 86))

                B s24 ->
                    Nothing

                C ->
                    (Just ({ a = 95, b = p19 }).b)

        C ->
            case C of
                A n25 ->
                    (v12 { a = 83, b = p19 } (Just p19))

                B s26 ->
                    (Just ({ a = v9, b = "s22" }).b)

                C ->
                    Nothing
