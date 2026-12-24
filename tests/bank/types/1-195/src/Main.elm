-- expect: reject types
-- expect-region: 40:29-40:30
module Main exposing (..)


type U
    = A Int
    | B String
    | C


type alias R =
    { a : Int
    , b : String
    }


v3 : Int -> Int -> U
v3 p1 p2 =
    case (Just "s17") of
        Just x4 ->
            case (Just "s35") of
                Just x5 ->
                    (A (String.length "s32"))

                Nothing ->
                    (A (String.length "s6"))

        Nothing ->
            case C of
                A n6 ->
                    (B "s19")

                B s7 ->
                    C

                C ->
                    (A (63 + 6))


v8 =
    { a = 97, b = ("s46" ++ 1) }


v10 p9 =
    if False then
        (List.map (\e11 -> (70 + 55)) (61 :: p9))

    else
        [ (String.length "s58"), 41 ]


v12 : U
v12 =
    (B ("s62" ++ "s66"))


v13 =
    (("s36" ++ "s86") ++ ("s35" ++ "s96"))


v16 : List Int -> Bool -> Int
v16 p14 p15 =
    let
        l17 =
            (Just (String.fromInt 19))
    in
    if p15 then
        if (96 == ({ v8 | a = 14 }).a) then
            (String.length "s48")

        else
            (String.length ("s41" ++ "s48"))

    else
        case (B (v8).b) of
            A n18 ->
                ((v8).a + (String.length v13))

            B s19 ->
                ((11 + 95) + ({ v8 | a = 47 }).a)

            C ->
                (String.length v13)


v21 : List Int -> String
v21 p20 =
    if (not (55 == 82)) then
        case (Just "s4") of
            Just x22 ->
                x22

            Nothing ->
                v13

    else
        if True then
            "s99"

        else
            if True then
                v13

            else
                "s61"
