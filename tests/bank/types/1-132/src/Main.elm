-- expect: reject types
-- expect-region: 42:35-42:36
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v1 : U
v1 =
    case (Just ("s17" ++ "s73")) of
        Just x2 ->
            (B x2)

        Nothing ->
            case (A (List.length [])) of
                A n3 ->
                    (B ("s84" ++ "s32"))

                B s4 ->
                    C

                C ->
                    (A 97)


v7 : Int -> Int -> Bool
v7 p5 p6 =
    (not False)


v10 p8 p9 =
    case C of
        A n11 ->
            case (Just (("s92" ++ 1) ++ "s10")) of
                Just x13 ->
                    (Just (String.fromInt n11))

                Nothing ->
                    (Just ({ a = 83, b = "s9" }).b)

        B s12 ->
            (Just "s61")

        C ->
            if (False && (87 < 31)) then
                (Just ({ a = 43, b = "s11" }).b)

            else
                Nothing


v16 : List Int -> U -> List Int
v16 p14 p15 =
    if (v7 ({ a = 37, b = "s79" }).a (38 + 58)) then
        []

    else
        (List.map (\e17 -> e17) p14)


v20 p18 p19 =
    case (v10 [ 9, 38 ] (String.fromInt 27)) of
        Just x21 ->
            let
                l22 =
                    v1
            in
            if (v7 (List.length []) 20) then
                (List.map (\e23 -> ({ a = 48, b = "s4" }).a) [ 18, 11 ])

            else
                []

        Nothing ->
            case (v10 [] ("s2" ++ "s67")) of
                Just x24 ->
                    [ 21, (List.length []) ]

                Nothing ->
                    []


v25 : R
v25 =
    { a = (String.length "s6"), b = ("s25" ++ "s44") }
