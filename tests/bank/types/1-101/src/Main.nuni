-- expect: reject types
-- expect-region: 17:28-17:29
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
    if ((False && True) && 1) then
        Nothing

    else
        (Just "s18")


v3 p2 =
    case C of
        A n4 ->
            case (A (String.length "s5")) of
                A n6 ->
                    n4

                B s7 ->
                    ({ a = 72, b = "s54" }).a

                C ->
                    ({ a = n4, b = "s81" }).a

        B s5 ->
            case C of
                A n8 ->
                    (List.length [ 63, n8 ])

                B s9 ->
                    51

                C ->
                    49

        C ->
            (List.length (List.map (\e10 -> e10) []))


v12 : String -> Int
v12 p11 =
    if (not (not False)) then
        ({ a = 0, b = "s15" }).a

    else
        case (Just "s22") of
            Just x13 ->
                28

            Nothing ->
                (List.length (List.map (\e14 -> 18) []))


v15 =
    case v1 of
        Just x16 ->
            (({ a = 32, b = "s70" }).a + (String.length "s6"))

        Nothing ->
            case C of
                A n17 ->
                    n17

                B s18 ->
                    69

                C ->
                    (v12 (String.fromInt 75))
